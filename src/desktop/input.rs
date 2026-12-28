//! Receive only raw mouse input, without capturing, filtering or replaying it.
use mouse_point::motion::Buttons;
use std::{cell::Cell, io, mem::size_of, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM},
    UI::{
        Input::{
            KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON},
            *,
        },
        WindowsAndMessaging::{
            RI_MOUSE_HWHEEL, RI_MOUSE_LEFT_BUTTON_DOWN, RI_MOUSE_LEFT_BUTTON_UP, RI_MOUSE_WHEEL,
        },
    },
};

#[derive(Default, Copy, Clone)]
pub struct Sample {
    pub active: bool,
    pressed: bool,
    wheel: bool,
}

impl Sample {
    fn record(&mut self, flags: u32, moved: bool) {
        self.pressed |= flags & RI_MOUSE_LEFT_BUTTON_DOWN != 0;
        self.wheel |= flags & (RI_MOUSE_WHEEL | RI_MOUSE_HWHEEL) != 0;
        self.active |= moved || self.pressed || self.wheel || flags & RI_MOUSE_LEFT_BUTTON_UP != 0;
    }

    pub fn buttons(self) -> Buttons {
        // Only the high bit describes the current physical button. Polling this
        // each frame also recovers a missing release after a desktop switch.
        let held = unsafe { GetAsyncKeyState(VK_LBUTTON as i32) < 0 };
        Buttons {
            pressed: self.pressed,
            held,
            scroll: self.wheel,
        }
    }
}

thread_local! {
    // Multiple packets can arrive between two frames, including a complete
    // press and release. Preserve the edges until the next frame consumes them.
    pub static PENDING: Cell<Sample> = Cell::new(Sample::default());
}

pub fn listen(hwnd: HWND, enabled: bool) -> io::Result<()> {
    let mouse = RAWINPUTDEVICE {
        usUsagePage: 1,
        usUsage: 2,
        dwFlags: if enabled {
            RIDEV_INPUTSINK
        } else {
            RIDEV_REMOVE
        },
        hwndTarget: if enabled { hwnd } else { null_mut() },
    };
    if unsafe { RegisterRawInputDevices(&mouse, 1, size_of::<RAWINPUTDEVICE>() as u32) } == 0 {
        return Err(io::Error::last_os_error());
    }
    PENDING.take();
    Ok(())
}

/// SAFETY: called synchronously with the lParam of a WM_INPUT message.
pub unsafe fn record(lp: LPARAM) {
    let mut raw = RAWINPUT::default();
    let mut size = size_of::<RAWINPUT>() as u32;
    let read = GetRawInputData(
        lp as HRAWINPUT,
        RID_INPUT,
        (&mut raw as *mut RAWINPUT).cast(),
        &mut size,
        size_of::<RAWINPUTHEADER>() as u32,
    );
    if read == u32::MAX || raw.header.dwType != RIM_TYPEMOUSE {
        return;
    }
    let mouse = raw.data.mouse;
    let flags = u32::from(mouse.Anonymous.Anonymous.usButtonFlags);
    let mut s = PENDING.get();
    s.record(flags, mouse.lLastX != 0 || mouse.lLastY != 0);
    PENDING.set(s);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_tap_and_release_only_both_wake_the_renderer() {
        let mut tap = Sample::default();
        tap.record(RI_MOUSE_LEFT_BUTTON_DOWN, false);
        tap.record(RI_MOUSE_LEFT_BUTTON_UP, false);
        assert!(tap.active && tap.pressed);
        let mut release = Sample::default();
        release.record(RI_MOUSE_LEFT_BUTTON_UP, false);
        assert!(release.active && !release.pressed);
    }
}
