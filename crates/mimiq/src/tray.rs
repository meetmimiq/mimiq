use std::cell::RefCell;
use std::future::ready;
use std::rc::Rc;

use futures::StreamExt;
use gpui::{App, AsyncApp, WindowHandle};
use platform::{Tray, TrayEvent, TrayItem};
use state::{Stage, Updates};
use views::companion::Companion;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Entry {
    Update,
    Open,
    Wrapped,
    Settings,
    Quit,
    Separator,
}

/// Shows the tray icon and answers it, for as long as the app runs.
pub async fn run(companion: WindowHandle<Companion>, cx: &mut AsyncApp) {
    let entries = Rc::new(RefCell::new(cx.update(|cx| menu(cx))));
    let items = cx.update(|cx| labelled(&entries.borrow(), cx));
    let Some((tray, mut events)) = Tray::new("Mimiq", items) else {
        eprintln!("mimiq: could not add the tray icon");
        return;
    };
    // Removed as the app quits, or a dead icon stays until the cursor passes over it.
    let tray = Rc::new(RefCell::new(Some(tray)));
    cx.update(|cx| {
        cx.on_app_quit({
            let tray = tray.clone();
            move |_| {
                tray.take();
                ready(())
            }
        })
        .detach();
        let shown = entries.clone();
        cx.observe(&Updates::global(cx), move |_, cx| {
            let changed = menu(cx);
            if let Some(tray) = &*tray.borrow() {
                tray.set_items(labelled(&changed, cx));
            }
            *shown.borrow_mut() = changed;
        })
        .detach();
    });
    while let Some(event) = events.next().await {
        let entry = match event {
            TrayEvent::Click => {
                let _ = companion.update(cx, |companion, window, cx| companion.toggle(window, cx));
                continue;
            }
            TrayEvent::Menu(index) => entries.borrow().get(index).copied(),
        };
        match entry {
            Some(Entry::Update) => {
                let _ = companion.update(cx, |companion, _, cx| companion.update(cx));
            }
            Some(Entry::Open) => {
                let _ = companion.update(cx, |companion, window, cx| companion.show(window, cx));
            }
            Some(Entry::Wrapped) => {
                let _ = companion.update(cx, |companion, window, cx| {
                    companion.open_wrapped(window, cx)
                });
            }
            Some(Entry::Settings) => cx.update(views::settings::open),
            Some(Entry::Quit) => cx.update(|cx| cx.quit()),
            Some(Entry::Separator) | None => {}
        }
    }
}

/// A newer version comes first, even when it was put off: it can still be installed from there.
fn menu(cx: &App) -> Vec<Entry> {
    let update: &[Entry] = match Updates::global(cx).read(cx).stage() {
        Stage::Ready => &[Entry::Update, Entry::Separator],
        _ => &[],
    };
    let always = [
        Entry::Open,
        Entry::Wrapped,
        Entry::Settings,
        Entry::Separator,
        Entry::Quit,
    ];
    [update, &always].concat()
}

fn labelled(entries: &[Entry], cx: &App) -> Vec<TrayItem> {
    let version = Updates::global(cx).read(cx).version();
    let label = |entry| match entry {
        Entry::Update => version.map(|version| format!("Update to {version}")),
        Entry::Open => Some("Open Mimiq".to_owned()),
        Entry::Wrapped => Some("Your year in review".to_owned()),
        Entry::Settings => Some("Settings…".to_owned()),
        Entry::Quit => Some("Quit Mimiq".to_owned()),
        Entry::Separator => None,
    };
    entries
        .iter()
        .map(|entry| label(*entry).map_or(TrayItem::Separator, TrayItem::Action))
        .collect()
}
