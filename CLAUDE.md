# Mimiq

A visual clipboard library for **Windows 11**: everything that gets copied (text, links, images, screenshots, colors, code, files) is kept, previewed as rich cards, organized by type, by source app and into custom categories, then reused in one gesture (paste, drag and drop, shortcut).

It is **not** just a Win+V replacement: it's a library to browse, organize and reuse what was copied.
Local-first, fast, native Windows 11.

Built in Rust with GPUI around the Companion, a small animated character above the taskbar that morphs into the clips panel.

## How to work

- The app UI is in **English**; code, comments and commits too.
- **Do not launch the app**, nor screenshot or monitor it: the user tests it themself. Stick to static checks: `cargo fmt`, `cargo clippy --all-targets -- -D warnings` and `cargo test` (unit tests at the bottom of each file, the database ones on SQLite in memory).
- The user often edits files themself: re-read before editing, and keep their changes.
- Look at the code directly instead of guessing.
- CI: `app.yml` runs the app's checks on Windows, x64 and ARM64.
- To release: set the version in `Cargo.toml`, then push the tag `v<version>`. `release.yml` drafts a GitHub release with the signed installer and `mimiq.json`, which tells the installed apps there is a newer version once the release is published.
- The showcase site lives in its own repo.

## Stack

- **Rust**, edition 2024.
- **GPUI** from our fork `meetmimiq/gpui` (itself a fork of `sonorahq/gpui`, which adds `pixel_snap`, layer transforms and text placed between pixels while it moves), pinned to one git `rev`. Pre-1.0 with frequent breaking changes: bump on purpose only.
- **SQLite** through `rusqlite`.
- **Win32** through the `windows` crate, only in `crates/platform/src/windows/`; the rest of the code stays portable.
- Animations: GPUI's `with_spring` for elements, `ui::Spring` (fixed 1/240 s substeps, interruptible with velocity kicks) for the companion drawn in a `canvas`.

## Crate layout

Cargo workspace, edition 2024, resolver 3, toolchain pinned in `rust-toolchain.toml`.

```
crates/
  mimiq/       binary: main, opens the companion's window; its icon is embedded from assets/app
  views/       the companion, the clips panel it morphs into, the settings window and the
               installer's, which is the uninstaller's too
  state/       GPUI entities shared by the views: the clips, kept in step with the clipboard,
               with their links' favicons fetched from the sites (ureq) and the text of their
               images and image files read in the background, the milestones, the settings, and the
               app's newer versions, looked for on GitHub, checked against our key and installed
  storage/     SQLite (no GPUI): schema and migrations, clips, how their texts look (the HTML
               and RTF copied with them), copied images (PNG, thumbnail and the text read in them),
               favicons (per host), collections (Favorites is the first), settings, kind detection
  ui/          design system: theme (colors, metrics, font), Spring, the text input, controls,
               icons (Gravity UI) and the Outfit and Geist Mono fonts, all embedded from assets/
  sound/       the companion's sound effects (no GPUI), embedded from assets/sounds and
               played with rodio
  platform/    OS integration: the overlay window (click-through, no activation, moved,
               hidden), the tray and window icons, launch at startup, one Mimiq at a time, running its
               installer, the foreground app and whether it is full screen, the clipboard,
               sending a paste, dragging a clip out, the shortcut heard from any app (a keyboard hook:
               Windows keeps Win+V for itself), reading the text in an image
               (Win32 in src/windows/, no-ops elsewhere)
```

`installer/windows/` holds the installer (NSIS, for the current user only), the script that builds it in
`target/installer`, and the one that writes `mimiq.json`, which the installed apps read. Its window is the app's, launched
from a temporary folder with `--setup`: it runs the same installer again, silent. The uninstaller does the same with
`--uninstall`. The releases' installer holds the app for x64 and for ARM64, and installs the one made for the PC. The
names of the files it installs and the options it launches the app with are shared with `platform`.

Dependency direction is strict, no back edge: `mimiq → views → state → storage`, `views → ui`, `mimiq, views → sound`, and `views, state → platform`.

- `ui` never knows about clips, storage or the platform.
- Only `platform` touches Win32.
- Migrations live in `storage/src/store.rs`, counted by `user_version`: append only, never edit one that shipped.
- Never hardcode a color, radius or size in a view: read them from `cx.theme()`. A literal is allowed only for a local detail declared as a module `const`.

## Product rules

- **History** = real copies (Ctrl+C). Content **dropped** from another app only goes into a collection, never into the history, until it is actually copied.
- Removing only takes a clip out of the shown tab; a clip left nowhere is deleted.
- The history stays in copy order; only a collection can be rearranged, by dragging its clips.
- Copies made from the app have "Mimiq" as their source.
- No "restore" detection: the app mirrors the real clipboard.
