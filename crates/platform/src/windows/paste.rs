use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_CONTROL, VK_V,
};

/// Sends Ctrl+V to the foreground window. False if Windows dropped some of the keys.
pub fn send_paste() -> bool {
    let key = |vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let v = [key(VK_V, KEYBD_EVENT_FLAGS(0)), key(VK_V, KEYEVENTF_KEYUP)];
    // Ctrl already held, as for a Ctrl+V held back: releasing it would let the next V type
    // a "v".
    let held = unsafe { GetAsyncKeyState(i32::from(VK_CONTROL.0)) as u16 & 0x8000 != 0 };
    let inputs: Vec<INPUT> = if held {
        v.to_vec()
    } else {
        [key(VK_CONTROL, KEYBD_EVENT_FLAGS(0))]
            .into_iter()
            .chain(v)
            .chain([key(VK_CONTROL, KEYEVENTF_KEYUP)])
            .collect()
    };
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    sent as usize == inputs.len()
}
