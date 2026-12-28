<div align="center">

# Mimiq

**Your clipboard, but it has a face.**

Mimiq remembers everything you copy, so you never lose a link, a color or a screenshot again.<br>
A small companion lives above your taskbar: click it, and all your copies are right there.

![Windows 11](https://img.shields.io/badge/Windows-11-0078D4?logo=windows11&logoColor=white)
![Local-first](https://img.shields.io/badge/data-stays%20on%20your%20PC-6E56CF)
[![License: AGPL-3.0](https://img.shields.io/badge/license-AGPL--3.0-blue)](LICENSE)

</div>

---

## Why Mimiq?

You copy dozens of things a day. Windows forgets most of them, and Win+V shows them as a plain list.

Mimiq keeps them all, shows each one as it really is (a color as a color, an image as an image), and lets you
paste any of them again in one click. Your copies stay on your computer: no account, no cloud.

## Meet your companion 👀

It sits quietly above your taskbar, and it pays attention to what you copy:

- Copy a **color**, and it turns that color.
- Copy **code**, and its eyes become `< >`.
- Copy an **image**, and it snaps it like a camera.
- Copy a **link**, and its eyes join into a 🔗.
- Copy a **password** from your password manager, and it looks away: it never keeps it.

It also keeps count: at 100, 1,000 or 10,000 copies, it throws confetti, and at midnight on New Year's Eve too.
And it dresses up on some days: pumpkin eyes on Halloween, sunglasses to nap in summer
and red and white fairy lights from December 1st to Christmas.
Or pick the outfit it always wears in the settings, its shape (a block, a jelly or an onigiri),
and whether Mimiq is in 3D or in 2D.

When nothing happens for a while, it falls asleep. When you play a game or watch a video full screen,
it slips behind the side of the screen and peeks back in after.
If you'd rather keep your screen clear, it can stay there: it then only comes out when you copy, or never.

## Getting started

1. **[Install Mimiq](#install).** The companion pops up above your taskbar.
2. **Copy something**, anywhere, as usual (<kbd>Ctrl</kbd> + <kbd>C</kbd>).
3. **Click the companion.** It opens into a panel with everything you copied.
4. **Click a clip** to paste it into the app you were using. That's it.

You can also **drag the companion** anywhere on your screen: it stays there, even after a restart.
**Turn your mouse wheel over it** to flip through your copies, pictures and colors included, without opening anything.

## What you can do

### 📋 Find anything you copied

- Everything is listed newest first, grouped by day: Today, Yesterday, and so on.
- **Search** by typing a few words, in any order. No need to get the capitals or accents right.
- The **text in your images** is searched too, image files included: look for a word you saw in a screenshot or a photo.
- **Click the app name** on a clip to see only what you copied from that app.
- **Pick a type** from the funnel in the search field to see only text, links, code, images, colors or files.

### 🖼️ See what you copied

- **Links** show the site's icon and the page's title and image.
- **Colors** show as a swatch, and you can copy them in another format (hex, `rgb()`, `hsl()` and more).
- **Images and screenshots** show as pictures, with the text in them ready to copy from their details.
- **Text and code** show with character, word and line counts, and in their details as they looked where you copied them: bold, colors, titles, lists.
- **Files and folders** show where they are, and open in one click.

Right-click a clip and choose **Details** to see it larger, with when and where it was copied: the app,
and for a copy from a web page, its site, to open the page again or see everything copied from there.

### ⚡ Use it again

- **Click** a clip to paste it where you were. Text looks as it did where you copied it: bold, colors, links, tables.
- **Drag** a clip into any app: a document, an email, a chat, a folder.
- **Right-click** a clip to copy it, see its details, add it to your favorites or remove it.
- **Paste several in a row**: <kbd>Ctrl</kbd> + click clips (or right-click and choose *Add to paste order*)
  to number them. Each <kbd>Ctrl</kbd> + <kbd>V</kbd> then pastes the next one, wherever you are; the
  companion's bubble shows which comes next, and its × cancels the order.

### ⭐ Keep what matters

- **Favorites**: right-click a clip and choose *Add to Favorites*. They wait in their own tab.
- **Collections**: click **+** next to the tabs to make one (for a project, a client, a recipe…),
  then drag clips onto its tab. Drag clips around inside it to put them in the order you like.
- Drag a collection's tab along the others to put the tabs in the order you like.
- Right-click a collection's tab to rename or delete it.

### 🧹 Stays tidy

By default, Mimiq keeps everything. If you'd rather it forget old copies, choose a period in the settings
(a day, a week, a month or a year). Your favorites and collections are never cleaned up.

## Settings

Click the ⚙️ in the panel, or right-click Mimiq's icon in the system tray and choose **Settings…**
Each setting is a poster, and Mimiq acts out what you choose:

- **Style**: Mimiq in 3D or in 2D
- **Shape**: a block, a jelly or an onigiri
- **Outfit**: dressed for the day, a pumpkin, sunglasses, fairy lights, or nothing
- **Presence**: always there, out only when you copy, or never
- **Sleep**: how long before it dozes off, 10 seconds to 5 minutes, or never
- **Voice**: the volume of its little sounds, or none
- **Shortcut** that opens Mimiq from any app: <kbd>Win</kbd> + <kbd>V</kbd>, another one, or none
- **Startup**: start Mimiq when you sign in to Windows
- **Memory**: how long clips are kept, a day to a year, or forever. You can also clear the history there: your favorites and collections stay

## Keyboard shortcuts

Everything works with the mouse. If your hands are on the keyboard, <kbd>Win</kbd> + <kbd>V</kbd> opens and closes the panel from any app, in place of Windows' own clipboard history. You can choose another shortcut in the settings.

Once the panel is open:

| Keys | What it does |
| --- | --- |
| <kbd>↑</kbd> <kbd>↓</kbd> | Move through your clips |
| <kbd>Enter</kbd> | Paste the selected clip |
| <kbd>Ctrl</kbd> + <kbd>C</kbd> | Copy the selected clip, without closing the panel |
| <kbd>Ctrl</kbd> + <kbd>D</kbd> | Add it to your favorites, or take it out |
| <kbd>Delete</kbd> | Remove it from the tab you're on |
| <kbd>Tab</kbd> | Go to the next tab (<kbd>Shift</kbd> + <kbd>Tab</kbd> for the previous one) |
| <kbd>Esc</kbd> | Clear the search, or close the panel |

## Questions

**Where are my copies kept?**
Only on your computer, in `%APPDATA%\Mimiq`. Nothing is sent to an account or a cloud.

**Does Mimiq go online at all?**
For two things only:

- to show a link's preview: it asks that site for its icon, title and image, like a chat app does when you paste a link;
- to look for a newer version of Mimiq on GitHub, a few times a day. Nothing about you or your copies is sent.

**Is the text in my images read online?**
No. Windows reads it, on your computer. It needs one of your Windows languages to have text recognition installed.

**Does it keep my passwords?**
No. Password managers mark the passwords they copy as private, and Mimiq skips them.

**If I remove a clip from a collection, is it gone?**
Only from that collection. A clip is deleted once it's in no tab at all.

**How do I quit Mimiq?**
Click **Quit Mimiq** at the bottom of the settings, or right-click its icon in the system tray and choose it there.

## Install

Download the file ending in `x64-setup.exe` from the [latest release](https://github.com/meetmimiq/mimiq/releases/latest) and open it,
then click **Install** and **Open Mimiq**. It doesn't need administrator rights.

Windows may warn you that it doesn't know the app yet: click **More info**, then **Run anyway**.

**When a new version is ready**, the companion tells you in a bubble. Click **Update**: it fills up, and a moment later
the new Mimiq is there, where you left it. The × puts it off for a week; you can still update from
**Version** in the settings, where you can also look for a new version yourself, or from Mimiq's icon in the system tray.

To uninstall it, go to **Settings › Apps** in Windows. Your copies stay on your PC, unless you choose to
delete them too.

<details>
<summary><b>For contributors</b></summary>

<br>

Mimiq is written in Rust with [GPUI](https://github.com/meetmimiq/gpui), the UI framework behind [Zed](https://zed.dev).
The code is split into crates under `crates/`; [CLAUDE.md](CLAUDE.md) describes how they fit together and the project's conventions.

To build and run it, install [Rust](https://rustup.rs), then run `cargo run --release`. In PowerShell 7,
`installer/build.ps1` makes the installer, in `target/installer`.

Before sending a change:

```bash
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```

Your first pull request also needs you to accept a short agreement: see [CONTRIBUTING.md](CONTRIBUTING.md).

Before this rewrite, the app was Micropaste, built with Tauri + Nuxt: it lives on in the git history, up to `v0.4.1`.

</details>

## License

Copyright (C) 2026 David Abou and contributors.

Mimiq is free software under the [GNU Affero General Public License, version 3](LICENSE): you can use, change and
share it. If you distribute it, changed or not, or let people use a changed version over a network, you have to offer
them its source code under the same license. It comes without any warranty.

Icons by [Gravity UI](https://gravity-ui.com/icons), fonts [Outfit](https://fonts.google.com/specimen/Outfit) and [Geist Mono](https://vercel.com/font).

---

<div align="center">

Made for people who copy a lot. 📋

</div>
