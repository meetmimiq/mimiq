//! The companion's sound effects, embedded from assets/sounds and mixed on the default output.

use std::io::Cursor;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rodio::{Decoder, DeviceSinkBuilder, Source, mixer::Mixer};

/// Every sound plays at the same gain: their levels are balanced in the files.
const VOLUME: f32 = 0.42;
/// Each play shifts by up to these ratios, so repeats don't sound mechanical. Notes barely
/// move, to stay in tune with one another.
const NOTE_DRIFT: f32 = 0.003;
const TOUCH_DRIFT: f32 = 0.03;
const GAIN_DRIFT: f32 = 0.08;
/// A sound asked again sooner than this is skipped, as when the wheel spins.
const SPACING: Duration = Duration::from_millis(45);
/// The major pentatonic scale every sound is written on, in semitones.
const SCALE: [f32; 5] = [0., 2., 4., 7., 9.];

macro_rules! sounds {
    ($($sound:ident $file:literal),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Sound {
            $($sound),*
        }

        impl Sound {
            #[cfg(test)]
            const ALL: &[Self] = &[$(Self::$sound),*];

            fn flac(self) -> &'static [u8] {
                match self {
                    $(Self::$sound => {
                        include_bytes!(concat!("../../../assets/sounds/", $file, ".flac"))
                    })*
                }
            }
        }
    };
}

// What each is for: assets/sounds/README.md.
sounds! {
    Hover "hover",
    Press "press",
    Lift "lift",
    Land "land",
    Throw "throw",
    Open "open",
    Close "close",
    Tick "tick",
    Expand "expand",
    Collapse "collapse",
    Peel "peel",
    Sort "sort",
    Copy "copy",
    Paste "paste",
    Shutter "shutter",
    Collect "collect",
    Hatch "hatch",
    Queue "queue",
    Scatter "scatter",
    Delete "delete",
    No "no",
    Hush "hush",
    Peek "peek",
    Merge "merge",
    Star "star",
    Split "split",
    Sprout "sprout",
    Wake "wake",
    Hello "hello",
    Notice "notice",
    Marvel "marvel",
    Purr "purr",
    Love "love",
    Cheer "cheer",
    CheerAgain "cheer_again",
    Scene "scene",
    Rain "rain",
    Tally "tally",
    Flood "flood",
    Gulp "gulp",
    Stamp "stamp",
    Hop "hop",
    Perch "perch",
    Pop "pop",
    Glint "glint",
    Spill "spill",
    Push "push",
    Zip "zip",
    Retract "retract",
    Card "card",
    CardOut "card_out",
    Yawn "yawn",
    Inhale "inhale",
    Unfold "unfold",
    Poster "poster",
    Choose "choose",
    Inflate "inflate",
    Flatten "flatten",
    Boo "boo",
    Shades "shades",
    Twinkle "twinkle",
    La "la",
    Keys "keys",
    Remember "remember",
    UhOh "uh_oh",
}

impl Sound {
    /// How far its pitch may drift: what has no clear note can move more.
    fn drift(self) -> f32 {
        match self {
            Self::Press
            | Self::Land
            | Self::Sort
            | Self::Shutter
            | Self::Delete
            | Self::Hush
            | Self::Purr => TOUCH_DRIFT,
            _ => NOTE_DRIFT,
        }
    }
}

static MIXER: OnceLock<Option<Mixer>> = OnceLock::new();
/// The user's volume, from 0 (muted) to 1, as `f32` bits.
static USER_VOLUME: AtomicU32 = AtomicU32::new(f32::to_bits(1.));
static LAST: Mutex<Option<(Sound, Instant)>> = Mutex::new(None);

/// Scales every sound from now on: 0 mutes them, 1 plays them as mixed.
pub fn set_volume(volume: f32) {
    USER_VOLUME.store(volume.clamp(0., 1.).to_bits(), Ordering::Relaxed);
}

/// Opens the default output device, off the main thread. Until it is open, or without one,
/// sounds are skipped.
pub fn init() {
    // The device sink stops the sound when dropped, and may not leave its thread.
    let spawned = std::thread::Builder::new().name("sound".into()).spawn(|| {
        match DeviceSinkBuilder::open_default_sink() {
            Ok(mut sink) => {
                sink.log_on_drop(false);
                let _ = MIXER.set(Some(sink.mixer().clone()));
                loop {
                    std::thread::park();
                }
            }
            Err(error) => {
                eprintln!("mimiq: no sound ({error})");
                let _ = MIXER.set(None);
            }
        }
    });
    if let Err(error) = spawned {
        eprintln!("mimiq: no sound ({error})");
    }
}

pub fn play(sound: Sound) {
    play_with(sound, 1., 1.);
}

/// Plays `sound` `steps` notes higher on the scale, or lower under 0.
pub fn play_note(sound: Sound, steps: i32) {
    play_with(sound, note(steps), 1.);
}

/// Plays `sound` faster and higher as `pitch` goes above 1, slower and lower under it, and
/// `gain` times as loud.
pub fn play_with(sound: Sound, pitch: f32, gain: f32) {
    start(sound, [(Duration::ZERO, pitch, gain)]);
}

/// Plays `sound` several times: each after so many ms, so many notes higher on the scale, and
/// so many times as loud. The output times them, not the frames, so a fast run stays even.
pub fn play_run(sound: Sound, run: impl IntoIterator<Item = (f32, i32, f32)>) {
    let run = run.into_iter().map(|(after, steps, gain)| {
        let after = Duration::from_secs_f32(after.max(0.) / 1000.);
        (after, note(steps), gain)
    });
    start(sound, run);
}

/// Each play starts after a while, with its pitch and its gain.
fn start(sound: Sound, plays: impl IntoIterator<Item = (Duration, f32, f32)>) {
    let Some(Some(mixer)) = MIXER.get() else {
        return;
    };
    let volume = f32::from_bits(USER_VOLUME.load(Ordering::Relaxed));
    if volume <= 0. || too_soon(sound) {
        return;
    }
    for (after, pitch, gain) in plays {
        let [pitch_drift, gain_drift] = drifts();
        match Decoder::new_flac(Cursor::new(sound.flac())) {
            Ok(decoded) => mixer.add(
                decoded
                    .speed(pitch * (1. + pitch_drift * sound.drift()))
                    .amplify(VOLUME * volume * gain * (1. + gain_drift * GAIN_DRIFT))
                    .delay(after),
            ),
            Err(error) => eprintln!("mimiq: {sound:?} could not play ({error})"),
        }
    }
}

/// The ratio that goes up the scale by `steps` notes.
fn note(steps: i32) -> f32 {
    let notes = SCALE.len() as i32;
    let octaves = steps.div_euclid(notes) as f32;
    2_f32.powf(octaves + SCALE[steps.rem_euclid(notes) as usize] / 12.)
}

fn too_soon(sound: Sound) -> bool {
    let Ok(mut last) = LAST.lock() else {
        return false;
    };
    let now = Instant::now();
    if last.is_some_and(|(played, at)| played == sound && now - at < SPACING) {
        return true;
    }
    *last = Some((sound, now));
    false
}

/// Two numbers from -1 to 1 that change from one call to the next.
fn drifts() -> [f32; 2] {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.subsec_nanos());
    let mut x = nanos ^ 0x9e37_79b9;
    [(); 2].map(|()| {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        x as f32 / u32::MAX as f32 * 2. - 1.
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_decodes() {
        for sound in Sound::ALL {
            let decoded = Decoder::new_flac(Cursor::new(sound.flac()));
            assert!(decoded.is_ok_and(|d| d.count() > 0), "{sound:?}");
        }
    }

    #[test]
    fn notes_climb_the_scale_by_octaves() {
        assert_eq!(note(0), 1.);
        assert_eq!(note(5), 2.);
        assert_eq!(note(-5), 0.5);
        assert!((note(3) - 1.498).abs() < 0.001);
        assert!((note(-2) - 0.749).abs() < 0.001);
    }
}
