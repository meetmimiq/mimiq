use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0,
};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForSingleObject};
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
use windows::core::{PCWSTR, w};

/// Of the user's session only: each user signed in has their own Mimiq.
const NAME: PCWSTR = w!(r"Local\Mimiq");

/// Makes this Mimiq the only one, for as long as it runs: it then hears each time the app is
/// launched again. If one runs already, tells it so and returns `None`.
pub fn run_alone() -> Option<UnboundedReceiver<()>> {
    run_alone_as(NAME)
}

fn run_alone_as(name: PCWSTR) -> Option<UnboundedReceiver<()>> {
    let (calls, receiver) = unbounded();
    let event = match unsafe { CreateEventW(None, false, false, name) } {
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
            let _ = SetEvent(event);
            let _ = CloseHandle(event);
        }
        return None;
    }
    // Never closed: the event is there for as long as the app runs.
    let event = event.0 as isize;
    std::thread::spawn(move || {
        let event = HANDLE(event as *mut _);
        while unsafe { WaitForSingleObject(event, INFINITE) } == WAIT_OBJECT_0
            && calls.unbounded_send(()).is_ok()
        {}
    });
    Some(receiver)
}

#[cfg(test)]
mod tests {
    use futures::StreamExt;
    use futures::executor::block_on;

    use super::*;

    #[test]
    fn launched_again_it_only_calls_the_one_running() {
        let name = w!(r"Local\MimiqTest");
        let mut calls = run_alone_as(name).expect("the first one runs");
        assert!(calls.try_recv().is_err());
        for _ in 0..2 {
            assert!(run_alone_as(name).is_none());
            assert_eq!(block_on(calls.next()), Some(()));
        }
    }
}
