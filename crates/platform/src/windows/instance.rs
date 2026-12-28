use std::time::{Duration, Instant};

use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, GetLastError,
    HANDLE, WAIT_OBJECT_0,
};
use windows::Win32::System::Threading::{
    CreateEventW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SYNCHRONIZATION_SYNCHRONIZE, SetEvent,
    WaitForMultipleObjects,
};
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
use windows::core::{PCWSTR, w};

use crate::Call;

/// The events the Mimiq that runs listens to. Of the user's session only: each user signed in has
/// their own Mimiq.
#[derive(Clone, Copy)]
struct Events {
    /// There for as long as it runs.
    open: PCWSTR,
    quit: PCWSTR,
}

const EVENTS: Events = Events {
    open: w!(r"Local\Mimiq"),
    quit: w!(r"Local\Mimiq.Quit"),
};

const QUITS_WITHIN: Duration = Duration::from_secs(10);
const CHECK_EVERY: Duration = Duration::from_millis(15);

/// Makes this Mimiq the only one, for as long as it runs: it then hears each time the app is
/// launched again, or asked to quit. If one runs already, tells it to open and returns `None`.
pub fn run_alone() -> Option<UnboundedReceiver<Call>> {
    run_alone_as(EVENTS)
}

/// Asks the Mimiq that runs to quit, if there is one, and waits for it. Returns whether none is
/// left.
pub fn quit_running() -> bool {
    quit_running_as(EVENTS, QUITS_WITHIN)
}

fn run_alone_as(events: Events) -> Option<UnboundedReceiver<Call>> {
    let (calls, receiver) = unbounded();
    let open = match unsafe { CreateEventW(None, false, false, events.open) } {
        Ok(event) => event,
        // The one that runs was started as administrator: it can't be told.
        Err(error) if error.code() == ERROR_ACCESS_DENIED.to_hresult() => return None,
        Err(error) => {
            eprintln!("mimiq: another launch would not be noticed ({error})");
            return Some(receiver);
        }
    };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe {
            // The user launched this one, so only it may let the other come to the front.
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            let _ = SetEvent(open);
            let _ = CloseHandle(open);
        }
        return None;
    }
    let mut listened = vec![(open.0 as isize, Call::Open)];
    match unsafe { CreateEventW(None, false, false, events.quit) } {
        Ok(quit) => listened.push((quit.0 as isize, Call::Quit)),
        Err(error) => eprintln!("mimiq: an update could not close the app ({error})"),
    }
    // Never closed: the events are there for as long as the app runs.
    std::thread::spawn(move || {
        let handles: Vec<HANDLE> = listened
            .iter()
            .map(|(event, _)| HANDLE(*event as *mut _))
            .collect();
        loop {
            let woken = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
            let call = listened.get(woken.0.wrapping_sub(WAIT_OBJECT_0.0) as usize);
            let Some((_, call)) = call else { break };
            if calls.unbounded_send(*call).is_err() {
                break;
            }
        }
    });
    Some(receiver)
}

fn quit_running_as(events: Events, within: Duration) -> bool {
    if let Ok(quit) = unsafe { OpenEventW(EVENT_MODIFY_STATE, false, events.quit) } {
        unsafe {
            let _ = SetEvent(quit);
            let _ = CloseHandle(quit);
        }
    }
    let asked_at = Instant::now();
    while runs(events) {
        if asked_at.elapsed() > within {
            return false;
        }
        std::thread::sleep(CHECK_EVERY);
    }
    true
}

fn runs(events: Events) -> bool {
    match unsafe { OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, false, events.open) } {
        Ok(event) => {
            let _ = unsafe { CloseHandle(event) };
            true
        }
        // Started as administrator, it is there but can't be opened.
        Err(error) => error.code() != ERROR_FILE_NOT_FOUND.to_hresult(),
    }
}

#[cfg(test)]
mod tests {
    use futures::StreamExt;
    use futures::executor::block_on;

    use super::*;

    #[test]
    fn launched_again_it_only_calls_the_one_running() {
        let events = Events {
            open: w!(r"Local\MimiqTest"),
            quit: w!(r"Local\MimiqTest.Quit"),
        };
        let mut calls = run_alone_as(events).expect("the first one runs");
        assert!(calls.try_recv().is_err());
        for _ in 0..2 {
            assert!(run_alone_as(events).is_none());
            assert_eq!(block_on(calls.next()), Some(Call::Open));
        }
    }

    #[test]
    fn the_one_running_is_asked_to_quit() {
        let events = Events {
            open: w!(r"Local\MimiqQuitTest"),
            quit: w!(r"Local\MimiqQuitTest.Quit"),
        };
        assert!(quit_running_as(events, Duration::ZERO));
        let mut calls = run_alone_as(events).expect("the first one runs");
        // This one hears it, and never quits.
        assert!(!quit_running_as(events, Duration::from_millis(50)));
        assert_eq!(block_on(calls.next()), Some(Call::Quit));
    }
}
