"""Renders every sound of the companion into this folder: `python render.py [name...]`.

Needs numpy, scipy and ffmpeg. README.md says what each sound is for.

Everything is made of three materials, in one small room, on the D major pentatonic scale:
- drops: the eyes. Two eyes, two notes, the left one on the left;
- a voice: the feelings, hummed through a mouth that changes shape;
- felt and air: the body and the panel.
"""

import subprocess
import sys
from pathlib import Path

import numpy as np
from scipy.signal import butter, fftconvolve, sosfilt

RATE = 48_000
HERE = Path(__file__).parent
LEFT, RIGHT = -0.35, 0.35

NOTES = {"C#": 1, "D": 2, "E": 4, "F#": 6, "A": 9, "B": 11}


def hz(note):
    return 440.0 * 2 ** ((NOTES[note[:-1]] - 9) / 12 + int(note[-1]) - 4)


def seconds(duration):
    return np.arange(int(duration * RATE)) / RATE


def ramp(t, start, end, over):
    """From `start` to `end`, eased, in `over` seconds."""
    x = np.clip(t / over, 0, 1)
    return start + (end - start) * x * x * (3 - 2 * x)


def attack(t, over):
    return np.sin(np.clip(t / over, 0, 1) * np.pi / 2) ** 2


def swell(t, rise, fall):
    """Up in `rise` seconds, down in `fall`."""
    return attack(t, rise) * attack(rise + fall - t, fall)


def sine(frequency):
    return np.sin(2 * np.pi * np.cumsum(frequency) / RATE)


def noise(t, seed, low, high):
    white = np.random.default_rng(seed).standard_normal(len(t) + 2000)
    return sosfilt(butter(2, [low, high], "band", fs=RATE, output="sos"), white)[2000:]


class Take:
    """What is being recorded: mono parts laid at a time and a place."""

    def __init__(self, duration):
        self.sound = np.zeros((int(duration * RATE), 2))

    def add(self, at, part, gain=1.0, pan=0.0):
        """`pan` from -1 (left) to 1 (right), which may move along the part."""
        angle = (np.asarray(pan) + 1) * np.pi / 4
        start = int(at * RATE)
        part = part[: max(0, len(self.sound) - start)]
        if np.ndim(angle):
            angle = angle[: len(part)]
        sides = np.stack([part * np.cos(angle), part * np.sin(angle)], axis=1)
        self.sound[start : start + len(part)] += sides * gain * np.sqrt(2)


# Drops


def drop(note, decay=0.16, scoop=3.0, bright=1.0):
    """An eye: a round note that scoops up into its pitch, as a bubble does."""
    f = hz(note) if isinstance(note, str) else note
    t = seconds(min(decay * 7, 1.6))
    bend = 2 ** (-scoop / 12 * np.exp(-t / 0.011))
    # A wooden bar's partials. Struck, then ringing: it must not sound like a beep.
    parts = [(1.0, 1.0, 1.0), (1.0025, 0.3, 1.1), (2.0, 0.22, 0.4), (3.93, 0.16, 0.14), (9.1, 0.04, 0.04)]
    out = np.zeros_like(t)
    for ratio, gain, lasts in parts:
        gain *= bright if ratio > 1.5 else 1
        lasts *= decay
        fades = 0.65 * np.exp(-t / (lasts * 0.38)) + 0.35 * np.exp(-t / (lasts * 1.15))
        out += gain * sine(f * ratio * bend) * fades
    contact = noise(t, 7, 500, 2800) * np.exp(-t / 0.003) * 0.05 * bright
    return (out + contact) * attack(t, 0.003)


def plip(start, end, over, decay):
    """Water closing on a bubble: a short sine shooting up."""
    t = seconds(decay * 8)
    f = start * (end / start) ** np.clip(t / over, 0, 1.4)
    return sine(f) * np.exp(-t / decay) * attack(t, 0.002)


def glide(start, end, over, duration, wobble=0.0, wobble_hz=12.0):
    """A drop pulled from a note to another, `wobble` semitones of jelly dying out after."""
    t = seconds(duration)
    f = hz(start) * (hz(end) / hz(start)) ** ramp(t, 0, 1, over)
    f = f * 2 ** (wobble / 12 * np.sin(2 * np.pi * wobble_hz * t) * np.exp(-t / 0.11))
    return sine(f) + 0.14 * sine(2 * f) + 0.05 * sine(3 * f)


# Voice

# How a mouth resonates: a frequency and a gain for each of its three formants.
MOUTHS = {
    "m": [(300, 1.0), (1100, 0.06), (2400, 0.02)],
    "u": [(380, 1.0), (850, 0.35), (2500, 0.05)],
    "o": [(560, 1.0), (1000, 0.6), (2700, 0.09)],
    "a": [(900, 1.0), (1450, 0.7), (3000, 0.16)],
    "i": [(400, 1.0), (2700, 0.34), (3500, 0.18)],
}


def voice(pitch, mouths, duration, breath=0.05, vibrato=0.0):
    """Hums through `pitch` [(time, note)], the mouth going through `mouths` [(time, shape)]."""
    t = seconds(duration)
    times, notes = zip(*pitch)
    f = 2 ** np.interp(t, times, [np.log2(hz(note)) for note in notes])
    smooth = np.hanning(int(0.03 * RATE))
    edge = len(smooth)
    f = np.convolve(np.pad(f, edge, "edge"), smooth / smooth.sum(), "same")[edge:-edge]
    f = f * 2 ** (vibrato / 12 * np.sin(2 * np.pi * 6.2 * t) * attack(t - 0.08, 0.15))
    at = [time for time, _ in mouths]
    formants = [
        [np.interp(t, at, [MOUTHS[shape][i][k] for _, shape in mouths]) for k in (0, 1)]
        for i in range(3)
    ]
    out = np.zeros_like(t)
    for n in range(1, 13):
        resonance = sum(
            gain * np.exp(-((np.log2(n * f / centre) / 0.42) ** 2)) for centre, gain in formants
        )
        audible = np.clip((9000 - n * f) / 2000, 0, 1)
        out += (resonance + 0.05) * audible * n**-0.55 * sine(n * f)
    return out + noise(t, 11, 900, 3500) * breath


# Felt and air


def thump(start, end, decay):
    """Something soft and round landing. Its upper partials are what small speakers play."""
    t = seconds(decay * 7)
    f = end + (start - end) * np.exp(-t / 0.018)
    body = sine(f) + 0.45 * sine(2 * f) * np.exp(-t / decay) + 0.22 * sine(3.1 * f) * np.exp(-t / 0.02)
    return body * np.exp(-t / decay) * attack(t, 0.0025)


def tap(low, high, decay, seed=3):
    t = seconds(decay * 8)
    return noise(t, seed, low, high) * np.exp(-t / decay) * attack(t, 0.001)


def air(start, end, duration, peak=0.4, seed=5):
    """A breath whose color slides from `start` to `end` Hz, loudest at `peak` of its length."""
    t = seconds(duration)
    white = np.random.default_rng(seed).standard_normal(len(t))
    centre = start * (end / start) ** (t / duration)
    g = np.tan(np.pi * centre / RATE)
    damping, low, band = 1.1, 0.0, 0.0
    out = np.empty_like(white)
    for i, x in enumerate(white):
        high = (x - low - (damping + g[i]) * band) / (1 + damping * g[i] + g[i] * g[i])
        rising = g[i] * high
        out[i] = rising + band
        falling = g[i] * out[i]
        band = rising + out[i]
        low += 2 * falling
    return out * swell(t, duration * peak, duration * (1 - peak))


def grains(duration, count, low, high, seed, rush=1.0):
    """Paper: `count` tiny creases, crowding at the start as `rush` grows."""
    rng = np.random.default_rng(seed)
    out = np.zeros(int(duration * RATE) + RATE // 10)
    for i in range(count):
        at = int(rng.random() ** rush * duration * RATE)
        centre = rng.uniform(low, high)
        crease = tap(centre * 0.7, centre * 1.35, rng.uniform(0.002, 0.007), seed + i + 1)
        out[at : at + len(crease)] += (crease * rng.uniform(0.3, 1))[: len(out) - at]
    return out


# The room and the mix


def room(sound, wet):
    """The same small wooden room around everything."""
    t = seconds(0.32)
    rng = np.random.default_rng(1)
    tail = rng.standard_normal((len(t), 2)) * np.exp(-t / 0.055)[:, None]
    tail[: int(0.006 * RATE)] = 0
    tail = sosfilt(butter(1, [250, 3200], "band", fs=RATE, output="sos"), tail, axis=0)
    tail /= np.sqrt((tail**2).sum(axis=0))
    sent = np.stack([fftconvolve(sound[:, side], tail[:, side]) for side in (0, 1)], axis=1)
    return sound + sent[: len(sound)] * wet


def loudness(sound):
    """The loudest 60 ms in dB, weighted as the ear hears."""
    spectrum = np.fft.rfft(sound, axis=0)
    f2 = np.fft.rfftfreq(len(sound), 1 / RATE) ** 2
    weight = (12194**2 * f2**2) / (
        (f2 + 20.6**2) * np.sqrt((f2 + 107.7**2) * (f2 + 737.9**2)) * (f2 + 12194**2)
    )
    heard = np.fft.irfft(spectrum * (weight * 1.2589)[:, None], len(sound), axis=0)
    window = int(0.06 * RATE)
    power = np.convolve((heard**2).mean(axis=1), np.ones(window) / window)
    return 10 * np.log10(power.max() + 1e-12)


def master(take, level, wet):
    sound = room(take.sound, wet)
    sound = sosfilt(butter(2, 70, "high", fs=RATE, output="sos"), sound, axis=0)
    sound = sosfilt(butter(1, 8500, "low", fs=RATE, output="sos"), sound, axis=0)
    for _ in range(3):
        sound = sound * 10 ** ((level - loudness(sound)) / 20)
        sound = np.where(np.abs(sound) > 0.6, np.sign(sound) * (0.6 + 0.3 * np.tanh((np.abs(sound) - 0.6) / 0.3)), sound)
    # What is left under -54 dB is cut off.
    heard = np.nonzero(np.abs(sound).max(axis=1) > 10 ** (-54 / 20))[0]
    sound = sound[: heard[-1] + 1]
    fade = min(len(sound), int(0.04 * RATE))
    sound[-fade:] *= np.linspace(1, 0, fade)[:, None] ** 2
    return sound


SOUNDS = {}


def sound(level, wet=0.22):
    """Registers a sound, at its loudness in dB: what is heard often is quiet."""

    def register(render):
        SOUNDS[render.__name__.rstrip("_")] = (render, level, wet)
        return render

    return register


# Touching it


@sound(-40)
def hover():
    take = Take(0.3)
    take.add(0, drop("A4", 0.035, scoop=5, bright=0.4))
    return take


@sound(-32, wet=0.12)
def press():
    take = Take(0.35)
    take.add(0, thump(260, 150, 0.035))
    t = seconds(0.12)
    take.add(0, glide("A4", "D4", 0.07, 0.12) * np.exp(-t / 0.03) * attack(t, 0.004), 0.5)
    take.add(0, tap(300, 1600, 0.004), 0.25)
    return take


@sound(-27)
def lift():
    take = Take(0.5)
    t = seconds(0.3)
    stretch = glide("D4", "A4", 0.09, 0.3, wobble=0.9, wobble_hz=13)
    take.add(0, stretch * np.exp(-t / 0.075) * attack(t, 0.008), 0.8)
    take.add(0.05, plip(500, 980, 0.03, 0.014), 0.4, 0.1)
    return take


@sound(-30, wet=0.14)
def land():
    take = Take(0.5)
    take.add(0, thump(230, 118, 0.05))
    take.add(0, tap(250, 1500, 0.006), 0.35)
    take.add(0.018, drop("D4", 0.06, scoop=-3, bright=0.5), 0.4)
    return take


@sound(-27)
def throw():
    take = Take(0.75)
    t = seconds(0.46)
    wee = voice(
        [(0, "A4"), (0.16, "E5"), (0.46, "D5")], [(0, "u"), (0.12, "i"), (0.46, "i")], 0.46, vibrato=0.35
    )
    across = ramp(t, -0.4, 0.4, 0.46)
    take.add(0, wee * swell(t, 0.07, 0.38) * np.exp(-t / 0.3), 0.6, across)
    take.add(0, air(500, 2400, 0.42, 0.35), 0.4, across[: int(0.42 * RATE)])
    return take


# The panel


@sound(-28)
def open_():
    take = Take(0.8)
    take.add(0, air(380, 1500, 0.3, 0.45), 0.7)
    for i, (note, pan) in enumerate([("D4", 0), ("A4", LEFT), ("D5", RIGHT)]):
        take.add(0.02 + i * 0.05, drop(note, 0.13, bright=0.6), 0.6 - 0.08 * i, pan)
    return take


@sound(-31)
def close():
    take = Take(0.6)
    take.add(0, air(1300, 350, 0.2, 0.3, seed=6), 0.6)
    for i, (note, pan) in enumerate([("A4", RIGHT), ("D4", 0)]):
        take.add(0.01 + i * 0.055, drop(note, 0.08, bright=0.4), 0.55, pan)
    take.add(0.12, thump(170, 120, 0.03), 0.35)
    return take


@sound(-35, wet=0.14)
def tick():
    take = Take(0.25)
    take.add(0, drop("D5", 0.028, scoop=1.5, bright=1.6))
    take.add(0, tap(700, 2600, 0.0035), 0.4)
    return take


@sound(-34)
def expand():
    take = Take(0.5)
    take.add(0, air(600, 1900, 0.2, 0.4), 0.7, np.linspace(0.5, -0.2, int(0.2 * RATE)))
    take.add(0.02, drop("E5", 0.06, bright=0.6), 0.5, RIGHT)
    take.add(0.085, drop("A5", 0.09, bright=0.6), 0.45, LEFT)
    return take


@sound(-35)
def collapse():
    take = Take(0.5)
    take.add(0, air(1800, 550, 0.18, 0.35, seed=6), 0.7, np.linspace(-0.2, 0.5, int(0.18 * RATE)))
    take.add(0.01, drop("A5", 0.05, bright=0.5), 0.42, LEFT)
    take.add(0.07, drop("E5", 0.07, bright=0.5), 0.5, RIGHT)
    return take


@sound(-33, wet=0.14)
def peel():
    """A clip comes unstuck. It hangs on A, for the drop to answer."""
    take = Take(0.4)
    take.add(0, tap(900, 2900, 0.004), 0.45)
    take.add(0.004, grains(0.05, 6, 1300, 3200, seed=102, rush=1.5), 0.4)
    take.add(0, air(480, 1800, 0.1, 0.5, seed=23), 0.4)
    take.add(0.008, plip(290, 560, 0.04, 0.016), 0.4)
    take.add(0.022, drop("A4", 0.045, scoop=4, bright=0.8), 0.6)
    return take


@sound(-29, wet=0.14)
def sort():
    take = Take(0.35)
    take.add(0, tap(500, 2200, 0.004), 0.5)
    take.add(0, drop("A4", 0.022, scoop=0, bright=2), 0.5, -0.1)
    take.add(0.045, thump(300, 210, 0.03), 0.8)
    take.add(0.045, drop("D5", 0.035, scoop=0, bright=2), 0.6, 0.1)
    return take


# The clips


@sound(-24)
def copy():
    """The drop splats, and 60 ms later bursts into the two eyes."""
    take = Take(0.9)
    take.add(0, plip(430, 1000, 0.045, 0.02), 0.75)
    take.add(0, thump(240, 150, 0.022), 0.4)
    take.add(0.060, drop("D5", 0.13), 0.85, LEFT)
    take.add(0.074, drop("A5", 0.15), 0.62, RIGHT)
    return take


@sound(-23)
def paste():
    """The answer to the copy: its high note, leaping to the octave with the hop."""
    take = Take(1.0)
    take.add(0, thump(220, 160, 0.02), 0.3)
    take.add(0, air(700, 2600, 0.2, 0.4), 0.35, np.linspace(0.1, -0.5, int(0.2 * RATE)))
    take.add(0, drop("A5", 0.07), 0.65, 0.1)
    take.add(0.078, drop("D6", 0.19), 0.72, -0.25)
    take.add(0.078, drop("D5", 0.13, bright=0.3), 0.3, -0.1)
    return take


@sound(-30, wet=0.12)
def shutter():
    """Shut, and open again 70 ms later."""
    take = Take(0.3)
    take.add(0, tap(1400, 4200, 0.005), 0.8, -0.1)
    take.add(0, drop("B4", 0.012, scoop=0, bright=2), 0.4)
    take.add(0.070, tap(900, 2800, 0.007, seed=4), 0.6, 0.1)
    take.add(0.070, drop("F#4", 0.014, scoop=0, bright=2), 0.35)
    return take


@sound(-26)
def collect():
    """Plop, into the jar, and the "+1" that rises."""
    take = Take(0.8)
    take.add(0, plip(260, 620, 0.07, 0.034), 0.95)
    take.add(0, thump(200, 130, 0.03), 0.4)
    take.add(0.085, drop("F#5", 0.07), 0.45, LEFT)
    take.add(0.150, drop("A5", 0.13), 0.42, RIGHT)
    return take


@sound(-25, wet=0.3)
def hatch():
    """A collection is born: its tab buds, then opens at 130 ms."""
    take = Take(1.4)
    take.add(0, plip(340, 900, 0.05, 0.022), 0.55)
    take.add(0, drop("F#5", 0.12, scoop=4), 0.74, LEFT)
    take.add(0.130, drop("D6", 0.24, bright=0.8), 0.66, RIGHT)
    take.add(0.130, drop("D5", 0.18, bright=0.3), 0.32)
    # A little of the star's twinkling.
    for i, note in enumerate(["A6", "F#6", "D7"]):
        pan = 0.5 * (-1) ** (i + 1)
        take.add(0.27 + i * 0.085, drop(note, 0.07, scoop=0.5, bright=0.3), 0.09 * 0.8**i, pan)
    return take


@sound(-27)
def queue():
    """One more clip in the paste order: played a note higher each time."""
    take = Take(0.6)
    take.add(0, tap(500, 2000, 0.004), 0.3)
    take.add(0, drop("D5", 0.11), 0.8)
    take.add(0.004, drop("D4", 0.07, bright=0.4), 0.35)
    return take


@sound(-29)
def scatter():
    """The paste order called off."""
    take = Take(0.6)
    for i, (note, pan) in enumerate([("A5", 0.1), ("F#5", -0.3), ("E5", 0.35), ("D5", -0.1)]):
        take.add(i * 0.042, drop(note, 0.05, scoop=-2, bright=0.7), 0.6 - 0.07 * i, pan)
    return take


@sound(-28)
def delete():
    """Crumpled for 150 ms, let go, and in the bin."""
    take = Take(0.8)
    take.add(0, grains(0.13, 26, 1300, 3800, seed=21, rush=0.8), 1.1)
    take.add(0, air(900, 1700, 0.15, 0.5, seed=9), 0.35)
    t = seconds(0.27)
    fall = glide("A4", "D4", 0.27, 0.27)
    take.add(0.15, fall * swell(t, 0.05, 0.22), 0.28, 0.1)
    take.add(0.42, thump(210, 125, 0.04), 0.6, 0.1)
    take.add(0.42, tap(600, 2400, 0.008), 0.35, 0.1)
    return take


@sound(-27)
def no():
    """ "Mm-mm": a hum for each shake of the head, 230 ms apart."""
    take = Take(0.75)
    t = seconds(0.17)
    first = voice([(0, "F#4"), (0.17, "E4")], [(0, "m"), (0.06, "u"), (0.17, "m")], 0.17, 0.02)
    take.add(0, first * swell(t, 0.025, 0.145), 0.8, 0.25)
    t = seconds(0.24)
    second = voice([(0, "D4"), (0.24, "C#4")], [(0, "m"), (0.07, "u"), (0.24, "m")], 0.24, 0.02)
    take.add(0.23, second * swell(t, 0.025, 0.215), 0.95, -0.25)
    return take


@sound(-30)
def hush():
    """ "Shh": the eyes shut on a secret."""
    take = Take(0.8)
    t = seconds(0.5)
    shh = noise(t, 31, 1700, 4200) * swell(t, 0.07, 0.43) * (0.8 + 0.2 * np.sin(2 * np.pi * 7 * t))
    take.add(0.03, shh, 0.8, np.linspace(0, -0.4, len(t)))
    t = seconds(0.16)
    take.add(0, glide("E5", "A4", 0.12, 0.16) * swell(t, 0.01, 0.15), 0.35, 0.1)
    return take


@sound(-30)
def peek():
    """An eye opens again, the right one, then the other 240 ms later."""
    take = Take(0.9)
    take.add(0, drop("E5", 0.07, scoop=5, bright=0.6), 0.45, RIGHT)
    take.add(0.240, drop("A5", 0.12, scoop=4, bright=0.8), 0.6, LEFT)
    return take


# Favorites


@sound(-27)
def merge():
    """The two notes rush into one, which `star` lights up 130 ms later."""
    take = Take(0.4)
    t = seconds(0.16)
    rush = swell(t, 0.12, 0.04) * (0.35 + 0.65 * np.clip(t / 0.12, 0, 1))
    for note, side in [("D5", LEFT), ("D6", RIGHT)]:
        take.add(0, glide(note, "A5", 0.12, 0.16) * rush, 0.5, np.linspace(side * 2, 0, len(t)))
    return take


@sound(-23, wet=0.35)
def star():
    take = Take(1.7)
    take.add(0, plip(700, 1500, 0.03, 0.016), 0.4)
    for i, (note, pan) in enumerate([("D5", 0), ("A5", LEFT), ("D6", RIGHT), ("F#6", LEFT), ("A6", RIGHT)]):
        take.add(i * 0.048, drop(note, 0.3 - 0.03 * i, bright=0.7), 0.62 - 0.1 * i, pan)
    # It twinkles as long as it shines.
    twinkles = ["D7", "A6", "F#6", "D7", "B6", "A6"]
    for i, note in enumerate(twinkles):
        pan = 0.6 * (-1) ** i
        take.add(0.33 + i * 0.095, drop(note, 0.07, scoop=0.5, bright=0.3), 0.1 * 0.86**i, pan)
    return take


@sound(-28)
def split():
    """`merge` backwards: one note parts into two."""
    take = Take(0.7)
    t = seconds(0.3)
    for note, side in [("D5", LEFT), ("D6", RIGHT)]:
        apart = glide("A5", note, 0.09, 0.3) * np.exp(-t / 0.075) * attack(t, 0.004)
        take.add(0, apart, 0.5, np.linspace(0, side * 1.6, len(t)))
    take.add(0, plip(600, 1200, 0.03, 0.014), 0.5)
    return take


# Its feelings


@sound(-26)
def sprout():
    """Out of the taskbar, all jelly."""
    take = Take(0.9)
    take.add(0, thump(190, 120, 0.05), 0.55)
    t = seconds(0.5)
    boing = glide("D4", "D5", 0.13, 0.5, wobble=1.6, wobble_hz=11)
    take.add(0, boing * np.exp(-t / 0.13) * attack(t, 0.015), 0.6)
    take.add(0.10, plip(520, 1150, 0.04, 0.018), 0.55)
    return take


@sound(-27)
def wake():
    """The right eye opens, then the left 80 ms later."""
    take = Take(0.8)
    t = seconds(0.2)
    oh = voice([(0, "D4"), (0.1, "A4"), (0.2, "A4")], [(0, "m"), (0.09, "o"), (0.2, "u")], 0.2)
    take.add(0, oh * swell(t, 0.03, 0.17), 0.3)
    take.add(0, drop("D5", 0.08, scoop=5), 0.65, RIGHT)
    take.add(0.080, drop("A5", 0.14, scoop=5), 0.6, LEFT)
    return take


@sound(-24)
def hello():
    """It says its name: "mi-miq", on the notes of the copy."""
    take = Take(1.2)
    t = seconds(0.17)
    mi = voice([(0, "D5"), (0.17, "D5")], [(0, "m"), (0.035, "m"), (0.075, "i"), (0.17, "i")], 0.17)
    take.add(0, mi * swell(t, 0.03, 0.14), 0.5)
    t = seconds(0.3)
    miq = voice(
        [(0, "A5"), (0.3, "A5")], [(0, "m"), (0.035, "m"), (0.075, "i"), (0.3, "i")], 0.3, vibrato=0.25
    )
    take.add(0.165, miq * swell(t, 0.03, 0.27) * np.exp(-t / 0.2), 0.5)
    take.add(0.02, drop("D5", 0.1), 0.4, LEFT)
    take.add(0.185, drop("A5", 0.2), 0.4, RIGHT)
    take.add(0.330, drop("D6", 0.22, bright=0.5), 0.26, 0)
    return take


@sound(-26)
def notice():
    """ "Oh?": files come over it."""
    take = Take(0.6)
    t = seconds(0.26)
    oh = voice([(0, "A4"), (0.08, "A4"), (0.24, "E5")], [(0, "u"), (0.1, "o"), (0.26, "o")], 0.26)
    take.add(0, oh * swell(t, 0.03, 0.23), 0.6)
    take.add(0, plip(450, 1050, 0.04, 0.018), 0.4)
    return take


@sound(-26)
def marvel():
    """ "Ooh" at what opens, and a smile 380 ms later."""
    take = Take(1.1)
    t = seconds(0.4)
    ooh = voice(
        [(0, "A4"), (0.16, "E5"), (0.4, "D5")], [(0, "u"), (0.2, "o"), (0.4, "u")], 0.4, vibrato=0.2
    )
    take.add(0, ooh * swell(t, 0.07, 0.33), 0.55)
    take.add(0.380, drop("D5", 0.1, bright=0.7), 0.42, LEFT)
    take.add(0.396, drop("A5", 0.16, bright=0.7), 0.42, RIGHT)
    return take


@sound(-33, wet=0.1)
def purr():
    """A breath in, a breath out. Played every 800 ms: its ends fade into the next one."""
    take = Take(1.0)
    rng = np.random.default_rng(41)
    at = 0.0
    while at < 0.86:
        inwards = at < 0.4
        part = at / 0.4 if inwards else (at - 0.4) / 0.46
        breath = np.sin(np.pi * np.clip(part, 0, 1)) ** 0.6
        beat = thump(215 if inwards else 180, 165 if inwards else 138, 0.013)
        level = breath * (0.6 if inwards else 1) * rng.uniform(0.85, 1.1)
        take.add(at, beat, level * 0.8, 0.12 * (-1) ** int(at * 50))
        take.add(at, tap(260, 900, 0.008, seed=int(at * 1000)), level * 0.45)
        at += (1 / 27 if inwards else 1 / 23) * rng.uniform(0.95, 1.05)
    return take


@sound(-25, wet=0.32)
def love():
    """Two heartbeats under a warm chord."""
    take = Take(1.6)
    for at, gain in [(0, 0.7), (0.15, 0.5), (0.56, 0.4), (0.71, 0.28)]:
        take.add(at, thump(170, 112, 0.05), gain)
    for i, (note, pan) in enumerate([("D5", 0), ("F#5", LEFT), ("A5", RIGHT), ("E6", 0)]):
        take.add(0.03 + i * 0.07, drop(note, 0.32, scoop=4, bright=0.4), 0.45 - 0.07 * i, pan)
    return take


def confetti(take, seed):
    take.add(0, thump(300, 170, 0.03), 0.6)
    take.add(0, tap(700, 3200, 0.012, seed), 0.6)
    paper = grains(0.75, 34, 1800, 4600, seed, rush=1.7)
    paper *= np.exp(-seconds(len(paper) / RATE)[: len(paper)] / 0.35)
    take.add(0.03, paper, 0.8, 0.5 * np.sin(np.linspace(0, 9, len(paper))))


@sound(-22, wet=0.3)
def cheer():
    """The first hop: the notes climb and wait..."""
    take = Take(1.4)
    confetti(take, 51)
    for i, (note, pan) in enumerate([("D5", 0), ("F#5", LEFT), ("A5", RIGHT), ("B5", 0)]):
        take.add(i * 0.062, drop(note, 0.13 + 0.03 * i), 0.6, pan)
    return take


@sound(-23, wet=0.35)
def cheer_again():
    """...for the second, 470 ms later, to land them."""
    take = Take(1.7)
    confetti(take, 71)
    for i, (note, pan) in enumerate([("A5", LEFT), ("D6", RIGHT), ("F#6", 0)]):
        take.add(i * 0.062, drop(note, 0.22), 0.55 - 0.1 * i, pan)
    take.add(0.062, drop("D5", 0.3, bright=0.4), 0.4)
    for i, note in enumerate(["A6", "D7", "B6", "A6"]):
        take.add(0.34 + i * 0.1, drop(note, 0.07, scoop=0.5, bright=0.3), 0.09 * 0.8**i, 0.6 * (-1) ** i)
    return take


# The year in review


@sound(-26, wet=0.35)
def scene():
    """A moment of the year begins: played a note higher than the one before."""
    take = Take(1.3)
    take.add(0, air(500, 1500, 0.3, 0.4), 0.3)
    take.add(0, drop("D4", 0.24, bright=0.8), 0.7)
    take.add(0.05, drop("D5", 0.2, bright=0.4), 0.3, LEFT)
    take.add(0.09, drop("A5", 0.16, bright=0.3), 0.14, RIGHT)
    return take


@sound(-37, wet=0.3)
def rain():
    """A dot falling on its pile, of hundreds."""
    take = Take(0.25)
    take.add(0, drop("D6", 0.022, scoop=4, bright=0.5))
    return take


@sound(-24, wet=0.3)
def tally():
    """The count is over."""
    take = Take(1.2)
    take.add(0, thump(240, 150, 0.04), 0.5)
    for i, (note, pan) in enumerate([("A4", 0), ("D5", LEFT), ("A5", RIGHT), ("D6", 0)]):
        take.add(i * 0.022, drop(note, 0.22), 0.5 - 0.06 * i, pan)
    return take


@sound(-25, wet=0.3)
def flood():
    """A color bursts and fills the panel."""
    take = Take(1.2)
    take.add(0, thump(260, 110, 0.08), 0.7)
    take.add(0, plip(260, 700, 0.09, 0.045), 0.6)
    take.add(0.02, air(1600, 320, 0.5, 0.15, seed=8), 0.9)
    rng = np.random.default_rng(61)
    for i in range(9):
        start = rng.uniform(420, 1100)
        at = 0.06 + 0.4 * rng.random() ** 1.3
        take.add(at, plip(start, start * 2, 0.035, 0.013), 0.22 * (1 - at), rng.uniform(-0.7, 0.7))
    return take


@sound(-31, wet=0.18)
def gulp():
    """The words on stage are sucked into the eyes, and swallowed 140 ms later."""
    take = Take(0.5)
    take.add(0, air(650, 2300, 0.15, 0.85, seed=12), 0.45)
    t = seconds(0.14)
    take.add(0, glide("D4", "A4", 0.14, 0.14) * swell(t, 0.12, 0.02), 0.25)
    take.add(0.14, plip(760, 330, 0.05, 0.03), 0.85)
    take.add(0.14, thump(220, 140, 0.028), 0.45)
    return take


@sound(-29, wet=0.25)
def stamp():
    """A big figure lands, 85 ms after it shows."""
    take = Take(0.9)
    take.add(0, air(1500, 500, 0.1, 0.8, seed=13), 0.35)
    take.add(0.085, thump(250, 125, 0.05), 0.8)
    take.add(0.085, tap(400, 2000, 0.006), 0.35)
    take.add(0.085, drop("D4", 0.14, scoop=0), 0.5)
    take.add(0.090, drop("A4", 0.12, scoop=0, bright=0.6), 0.28, LEFT)
    take.add(0.095, drop("D5", 0.12, scoop=0, bright=0.6), 0.22, RIGHT)
    return take


@sound(-33)
def hop():
    """The eyes jump to another place."""
    take = Take(0.4)
    t = seconds(0.2)
    take.add(0, glide("D4", "D5", 0.1, 0.2) * np.exp(-t / 0.05) * attack(t, 0.006), 0.7)
    take.add(0.03, plip(560, 1050, 0.03, 0.012), 0.3)
    return take


@sound(-33, wet=0.16)
def perch():
    """The eyes land on something."""
    take = Take(0.35)
    take.add(0, thump(240, 160, 0.024), 0.7)
    take.add(0, tap(400, 1900, 0.004), 0.35)
    take.add(0, drop("D5", 0.04, scoop=-1.5, bright=0.7), 0.5)
    return take


@sound(-31)
def pop():
    """Something small pops up: a note higher for each of a row."""
    take = Take(0.4)
    take.add(0, plip(480, 1200, 0.04, 0.015), 0.6)
    take.add(0.012, drop("D5", 0.07, scoop=4, bright=0.8), 0.7)
    return take


@sound(-35, wet=0.4)
def glint():
    """A light comes on: played in runs."""
    take = Take(0.5)
    take.add(0, drop("D6", 0.06, scoop=0.3, bright=0.7))
    return take


@sound(-30, wet=0.25)
def spill():
    """What was piled up falls out of the bottom."""
    take = Take(1.0)
    rng = np.random.default_rng(81)
    for i in range(26):
        at = 0.42 * rng.random() ** 0.8
        note = rng.choice(["D6", "B5", "A5", "F#5", "E5", "D5"], p=[0.1, 0.15, 0.2, 0.2, 0.15, 0.2])
        f = hz(note) * (1 - 0.35 * at)
        take.add(at, plip(f, f * 0.62, 0.06, 0.02), 0.4 * rng.uniform(0.5, 1), rng.uniform(-0.7, 0.7))
    take.add(0.05, air(1500, 320, 0.55, 0.3, seed=14), 0.5)
    return take


@sound(-29)
def push():
    """The eyes lean on the first bar and push it out, humming with the effort."""
    take = Take(0.9)
    t = seconds(0.5)
    hum = voice([(0, "D4"), (0.2, "E4"), (0.5, "A4")], [(0, "m"), (0.35, "m"), (0.5, "u")], 0.5, 0.03)
    across = ramp(t, -0.4, 0.4, 0.5)
    take.add(0, hum * swell(t, 0.06, 0.44) * (0.88 + 0.12 * np.sin(2 * np.pi * 15 * t)), 0.55, across)
    rub = noise(t, 91, 350, 1300) * swell(t, 0.05, 0.45) * (0.7 + 0.3 * np.sin(2 * np.pi * 22 * t))
    take.add(0, rub, 0.5, across)
    take.add(0.46, drop("A4", 0.06, bright=0.6), 0.4, 0.4)
    return take


@sound(-32)
def zip_():
    """A bar shoots out: higher when it goes further."""
    take = Take(0.4)
    t = seconds(0.18)
    out = glide("D4", "D5", 0.1, 0.18) * np.exp(-t / 0.06) * attack(t, 0.01)
    take.add(0, out, 0.6, np.linspace(-0.4, 0.3, len(t)))
    take.add(0, air(600, 2000, 0.12, 0.6, seed=15), 0.3)
    take.add(0.1, tap(700, 2400, 0.003), 0.25, 0.3)
    return take


@sound(-31)
def retract():
    """Everything is pulled back in."""
    take = Take(0.6)
    t = seconds(0.3)
    back = glide("A5", "D4", 0.26, 0.3) * swell(t, 0.04, 0.26)
    take.add(0, back, 0.35, np.linspace(0.4, -0.3, len(t)))
    take.add(0, air(2000, 420, 0.3, 0.3, seed=16), 0.5)
    take.add(0.26, plip(520, 300, 0.04, 0.02), 0.5, -0.3)
    return take


@sound(-29, wet=0.2)
def card():
    """The card drops in, lands at 87 ms and bounces once."""
    take = Take(0.7)
    take.add(0, air(1900, 600, 0.1, 0.85, seed=17), 0.6)
    take.add(0.087, thump(210, 118, 0.05), 0.9)
    take.add(0.087, tap(500, 2600, 0.012), 0.6)
    take.add(0.087, grains(0.09, 7, 1500, 3600, seed=101, rush=1.6), 0.5)
    take.add(0.235, thump(230, 140, 0.03), 0.3)
    take.add(0.235, tap(500, 2200, 0.006), 0.18)
    return take


@sound(-31)
def card_out():
    """It hops, and slides down out of sight."""
    take = Take(0.8)
    take.add(0, air(500, 1500, 0.16, 0.6, seed=18), 0.5)
    take.add(0.12, air(1500, 280, 0.45, 0.3, seed=19), 0.8)
    t = seconds(0.4)
    take.add(0.12, glide("D5", "D4", 0.4, 0.4) * swell(t, 0.08, 0.32), 0.14)
    return take


@sound(-28, wet=0.25)
def yawn():
    """Up too late."""
    take = Take(1.4)
    t = seconds(0.95)
    pitch = [(0, "F#4"), (0.22, "A4"), (0.5, "F#4"), (0.95, "D4")]
    mouths = [(0, "m"), (0.15, "a"), (0.5, "a"), (0.75, "o"), (0.95, "m")]
    take.add(0, voice(pitch, mouths, 0.95, breath=0.14, vibrato=0.12) * swell(t, 0.16, 0.79), 0.6)
    return take


@sound(-32)
def inhale():
    """It fills up with color, and bursts 170 ms later."""
    take = Take(0.3)
    take.add(0, air(500, 2600, 0.19, 0.88, seed=20), 0.8)
    t = seconds(0.18)
    take.add(0, voice([(0, "D4"), (0.18, "A4")], [(0, "u"), (0.18, "o")], 0.18) * swell(t, 0.15, 0.03), 0.25)
    return take


@sound(-30, wet=0.28)
def unfold():
    """A chip opens into its tile: a note higher for each."""
    take = Take(0.8)
    take.add(0, air(500, 1700, 0.18, 0.5, seed=22), 0.4)
    take.add(0.01, drop("D4", 0.1, bright=0.6), 0.5)
    take.add(0.06, drop("D5", 0.14, bright=0.7), 0.5, LEFT)
    take.add(0.10, drop("A5", 0.1, bright=0.4), 0.2, RIGHT)
    return take


# The settings


@sound(-29, wet=0.28)
def poster():
    """A color spreads from under its feet, a word standing up behind it: each poster has its note."""
    take = Take(1.2)
    take.add(0, air(420, 1700, 0.42, 0.45, seed=24), 0.5)
    take.add(0, thump(230, 130, 0.04), 0.45)
    take.add(0, plip(260, 620, 0.06, 0.03), 0.35)
    take.add(0.060, drop("D4", 0.16, bright=0.5), 0.35)
    take.add(0.070, drop("D5", 0.14, bright=0.7), 0.55, LEFT)
    take.add(0.150, drop("A5", 0.17, bright=0.6), 0.42, RIGHT)
    return take


@sound(-33, wet=0.15)
def choose():
    """The knob slides over and settles 80 ms later, as high as the choice."""
    take = Take(0.45)
    take.add(0, tap(600, 2200, 0.003), 0.3, -0.1)
    t = seconds(0.11)
    take.add(0, glide("A4", "D5", 0.08, 0.11) * swell(t, 0.06, 0.05), 0.22)
    take.add(0.080, thump(280, 190, 0.025), 0.5, 0.1)
    take.add(0.080, drop("D5", 0.05, scoop=1, bright=1.2), 0.7, 0.1)
    return take


@sound(-27)
def inflate():
    """It swells into a solid: a breath in, then all jelly."""
    take = Take(0.95)
    take.add(0, air(380, 1900, 0.26, 0.8, seed=25), 0.5)
    t = seconds(0.6)
    boing = glide("D4", "A4", 0.24, 0.6, wobble=1.3, wobble_hz=10)
    take.add(0.03, boing * np.exp(-t / 0.17) * attack(t, 0.06), 0.6)
    take.add(0.200, plip(480, 1050, 0.04, 0.018), 0.45)
    take.add(0.200, drop("D5", 0.11, scoop=4, bright=0.6), 0.4, LEFT)
    take.add(0.260, drop("A5", 0.13, scoop=4, bright=0.6), 0.34, RIGHT)
    return take


@sound(-28)
def flatten():
    """The air goes out, and what is left slaps down like a sheet 210 ms later."""
    take = Take(0.6)
    take.add(0, air(1900, 380, 0.24, 0.2, seed=26), 0.6)
    t = seconds(0.24)
    take.add(0, glide("A4", "D4", 0.22, 0.24) * swell(t, 0.02, 0.22), 0.35)
    take.add(0.210, thump(240, 140, 0.03), 0.6)
    take.add(0.210, tap(700, 3000, 0.006), 0.5)
    take.add(0.210, grains(0.05, 5, 1500, 3400, seed=103, rush=1.5), 0.35)
    take.add(0.215, drop("D4", 0.06, scoop=-2, bright=1.2), 0.4)
    return take


@sound(-27, wet=0.4)
def boo():
    """ "Oo-ooh", by candlelight: its eyes are a pumpkin's."""
    take = Take(1.3)
    t = seconds(0.85)
    pitch = [(0, "D4"), (0.18, "A4"), (0.5, "B4"), (0.85, "F#4")]
    ooh = voice(pitch, [(0, "u"), (0.3, "o"), (0.85, "u")], 0.85, breath=0.16, vibrato=0.9)
    take.add(0, ooh * swell(t, 0.14, 0.71), 0.55, np.linspace(-0.5, 0.5, len(t)))
    take.add(0, air(300, 900, 0.8, 0.5, seed=27), 0.35)
    take.add(0.05, grains(0.6, 9, 900, 2600, seed=104), 0.25)
    return take


@sound(-28)
def shades():
    """Sunglasses click on, one lens then the other, and the light runs over them: "mm-hm"."""
    take = Take(0.9)
    take.add(0, tap(1200, 3800, 0.004), 0.6, LEFT)
    take.add(0.045, tap(1000, 3200, 0.005, seed=4), 0.5, RIGHT)
    t = seconds(0.36)
    pitch = [(0, "D4"), (0.12, "D4"), (0.2, "A4"), (0.36, "F#4")]
    mm = voice(pitch, [(0, "m"), (0.18, "m"), (0.24, "u"), (0.36, "m")], 0.36, 0.02)
    take.add(0.120, mm * swell(t, 0.03, 0.33), 0.75)
    for i, note in enumerate(["A5", "D6", "F#6"]):
        take.add(0.30 + i * 0.045, drop(note, 0.06, scoop=0.5, bright=0.4), 0.16, -0.4 + 0.4 * i)
    return take


@sound(-29, wet=0.25)
def twinkle():
    """Fairy lights come on one after the other, all the way round it, 55 ms apart."""
    take = Take(1.2)
    take.add(0, tap(1100, 3400, 0.004), 0.4)
    for i, note in enumerate(["D6", "F#6", "A5", "B5", "D6", "A6", "F#6", "D7"]):
        side = 0.6 * np.sin(i / 8 * 2 * np.pi)
        take.add(0.03 + i * 0.055, drop(note, 0.09, scoop=0.7, bright=0.5), 0.3 - 0.015 * i, side)
    return take


@sound(-29)
def la():
    """ "La": its voice as the volume is dragged, higher as it gets louder."""
    take = Take(0.35)
    t = seconds(0.2)
    sung = voice([(0, "D4"), (0.2, "D4")], [(0, "m"), (0.03, "o"), (0.08, "a"), (0.2, "a")], 0.2, 0.03)
    take.add(0, sung * swell(t, 0.015, 0.185), 0.7)
    return take


@sound(-27, wet=0.14)
def keys():
    """Two keys go down 75 ms apart, and ring its two notes."""
    take = Take(0.8)
    for at, low, note, pan in [(0, 240, "D5", LEFT), (0.075, 300, "A5", RIGHT)]:
        take.add(at, tap(900, 3600, 0.004), 0.6, pan * 0.6)
        take.add(at, thump(low, low * 0.62, 0.028), 0.7, pan * 0.6)
        take.add(at + 0.055, tap(700, 2600, 0.003, seed=4), 0.25, pan * 0.6)
        take.add(at + 0.010, drop(note, 0.12), 0.5, pan)
    return take


@sound(-32, wet=0.4)
def remember():
    """A note that is kept. Played in runs: it comes back for as long as it remembers."""
    take = Take(0.9)
    take.add(0, drop("D5", 0.14, scoop=2, bright=0.6), 0.7, -0.1)
    take.add(0.010, drop("A5", 0.1, bright=0.3), 0.25, RIGHT)
    return take


@sound(-27)
def uh_oh():
    """ "Uh-oh": is it sure?"""
    take = Take(0.75)
    t = seconds(0.13)
    uh = voice([(0, "A4"), (0.13, "A4")], [(0, "o"), (0.13, "a")], 0.13, 0.02)
    take.add(0, uh * swell(t, 0.012, 0.118), 0.65, LEFT)
    t = seconds(0.32)
    oh = voice([(0, "E4"), (0.32, "D4")], [(0, "u"), (0.06, "o"), (0.32, "u")], 0.32, 0.03, vibrato=0.1)
    take.add(0.190, oh * swell(t, 0.02, 0.3), 0.7, RIGHT)
    return take


def main():
    for name in sys.argv[1:] or SOUNDS:
        render, level, wet = SOUNDS[name]
        rendered = master(render(), level, wet)
        pcm = np.round(rendered * 32767).astype("<i2").tobytes()
        raw = ["-f", "s16le", "-ar", str(RATE), "-ac", "2", "-i", "-"]
        flac = ["-compression_level", "12", str(HERE / f"{name}.flac")]
        subprocess.run(["ffmpeg", "-loglevel", "error", "-y", *raw, *flac], input=pcm, check=True)
        peak = 20 * np.log10(np.abs(rendered).max())
        print(f"{name:12} {len(rendered) / RATE * 1000:5.0f} ms  {loudness(rendered):6.1f} dB  peak {peak:6.1f}")


if __name__ == "__main__":
    main()
