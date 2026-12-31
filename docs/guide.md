# Using Mimiq

## Install and update

[Download](https://github.com/meetmimiq/mimiq/releases/latest) the file ending in `setup.exe`, open it, then click **Install**. It's for Windows 11,
and doesn't need administrator rights. Windows may say it doesn't know the app yet: click **More info**, then **Run anyway**.

When a new version is ready, Mimiq tells you in a bubble: click **Update**. You can also look for one yourself, from
**About** in the settings.

To uninstall it, go to **Settings › Apps** in Windows. Your copies stay on your PC, unless you choose to delete them too.

## What it can do

- **Find** a clip by typing a few words, even the ones inside your screenshots.
- **Drag** a clip into any app, or turn the mouse wheel over Mimiq to flip through your copies without opening anything.
- **Paste several in a row**: <kbd>Ctrl</kbd> + click clips to number them, then each <kbd>Ctrl</kbd> + <kbd>V</kbd> pastes the next one.
- **Keep** the best in your favorites and in collections: right-click a clip, or drag it onto a tab.
- **Copy** a color in another format, or the text in an image: right-click a clip, then **Details**.
- **Change** Mimiq's shape, its outfit, its sounds, and when it shows up, in the settings.

## Shortcuts

Everything works with the mouse. <kbd>Win</kbd> + <kbd>V</kbd> opens and closes Mimiq from any app, in place of Windows' own clipboard history. You can
choose another shortcut in the settings. Once it's open:

| Keys | What it does |
| --- | --- |
| <kbd>↑</kbd> <kbd>↓</kbd> | Move through your clips |
| <kbd>Enter</kbd> | Paste the selected clip |
| <kbd>Ctrl</kbd> + <kbd>C</kbd> | Copy the selected clip, without closing the panel |
| <kbd>Ctrl</kbd> + <kbd>D</kbd> | Add it to your favorites, or take it out |
| <kbd>Delete</kbd> | Remove it from the tab you're on |
| <kbd>Tab</kbd> | Go to the next tab (<kbd>Shift</kbd> + <kbd>Tab</kbd> for the previous one) |
| <kbd>Esc</kbd> | Clear the search, or close the panel |

## Privacy

Your copies are kept on your computer, in `%APPDATA%\Mimiq`. They stay there forever, unless you choose a day, a week, a month or a year in
the settings, under **Memory**. The text in your images is read on your computer too, by Windows: it needs text
recognition installed for one of your Windows languages.

Mimiq goes online for three things only:

- **New versions**: it asks GitHub for them a few times a day. Nothing about you or your copies is sent.
- **Site icons**: it asks for the icon of the site a link you copied goes to, and of the site you copied something from, even one on
  your own network.
- **Link previews**: when you open the details of a link, it opens its page to show its title and image. It never does for a link that
  looks private, like one to reset a password or with a long secret in it, as it may work only once.

Without `https://`, `http://` or `www.`, a text only counts as a link if it has a common ending, like `nuxt.com`. `main.rs` doesn't.

What it found is deleted with the last copy that shows it.

It doesn't keep the copies an app marks as private, as most password managers do. A password copied from anywhere else is kept like
any other text: remove it from the history yourself.
