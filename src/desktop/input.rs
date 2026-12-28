//! Observe the pointer without capturing, filtering or replaying mouse input.
use mouse_point::motion::{Paw, PointerInput};
use std::{cell::Cell, io, mem::size_of, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, POINT},
    UI::{
        Input::{
            KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON},
            *,
        },
        WindowsAndMessaging::{
            GetCursorInfo, GetCursorPos, LoadCursorW, CURSORINFO, CURSOR_SHOWING, HCURSOR,
            IDC_APPSTARTING, IDC_WAIT, RI_MOUSE_HWHEEL, RI_MOUSE_LEFT_BUTTON_DOWN,
            RI_MOUSE_LEFT_BUTTON_UP, RI_MOUSE_MIDDLE_BUTTON_DOWN, RI_MOUSE_MIDDLE_BUTTON_UP,
            RI_MOUSE_RIGHT_BUTTON_DOWN, RI_MOUSE_RIGHT_BUTTON_UP, RI_MOUSE_WHEEL,
        },
    },
};

#[derive(Default, Copy, Clone)]
pub struct Sample {
    pub active: bool,
    pressed: u32,
    wheel: bool,
}

impl Sample {
    fn record(&mut self, flags: u32, moved: bool) {
        const DOWN: u32 =
            RI_MOUSE_LEFT_BUTTON_DOWN | RI_MOUSE_RIGHT_BUTTON_DOWN | RI_MOUSE_MIDDLE_BUTTON_DOWN;
        const UP: u32 =
            RI_MOUSE_LEFT_BUTTON_UP | RI_MOUSE_RIGHT_BUTTON_UP | RI_MOUSE_MIDDLE_BUTTON_UP;
        const WHEEL: u32 = RI_MOUSE_WHEEL | RI_MOUSE_HWHEEL;
        self.pressed |= flags & DOWN;
        self.wheel |= flags & WHEEL != 0;
        self.active |= moved || flags & (UP | DOWN | WHEEL) != 0;
    }

    pub fn input(self, busy: bool) -> PointerInput {
        // Only the high bit describes the current physical button. Polling this
        // each frame also recovers a missing release after a desktop switch.
        let mut held = 0;
        for (key, flag) in [
            (VK_LBUTTON, RI_MOUSE_LEFT_BUTTON_DOWN),
            (VK_RBUTTON, RI_MOUSE_RIGHT_BUTTON_DOWN),
            (VK_MBUTTON, RI_MOUSE_MIDDLE_BUTTON_DOWN),
        ] {
            if unsafe { GetAsyncKeyState(key as i32) } < 0 {
                held |= flag;
            }
        }
        self.combine(held, busy)
    }

    fn combine(self, held: u32, busy: bool) -> PointerInput {
        // A middle click or a left/right chord raises both paws. Include
        // button-down edges so taps shorter than a frame are still visible.
        let paw = match held | self.pressed {
            0 | RI_MOUSE_LEFT_BUTTON_DOWN => Paw::Left,
            RI_MOUSE_RIGHT_BUTTON_DOWN => Paw::Right,
            _ => Paw::Both,
        };
        PointerInput {
            paw,
            pressed: self.pressed != 0,
            held: held != 0,
            scroll: self.wheel,
            busy,
        }
    }
}

#[derive(Default)]
pub struct CursorState {
    previous: HCURSOR,
    busy: bool,
}

impl CursorState {
    pub fn read(&mut self) -> Option<(POINT, bool)> {
        let mut info = CURSORINFO {
            cbSize: size_of::<CURSORINFO>() as u32,
            ..Default::default()
        };
        if unsafe { GetCursorInfo(&mut info) } != 0 {
            return Some((info.ptScreenPos, self.is_busy(&info)));
        }
        let mut pos = POINT::default();
        (unsafe { GetCursorPos(&mut pos) } != 0).then_some((pos, false))
    }

    fn is_busy(&mut self, info: &CURSORINFO) -> bool {
        if info.flags != CURSOR_SHOWING || info.hCursor.is_null() {
            return false;
        }
        if self.previous != info.hCursor {
            // These are shared system cursors. Compare handles only when the
            // shape changes and leave ownership with Windows.
            self.previous = info.hCursor;
            self.busy = [IDC_WAIT, IDC_APPSTARTING]
                .into_iter()
                .any(|id| unsafe { LoadCursorW(null_mut(), id) == info.hCursor });
        }
        self.busy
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
        for (down, up, paw) in [
            (
                RI_MOUSE_LEFT_BUTTON_DOWN,
                RI_MOUSE_LEFT_BUTTON_UP,
                Paw::Left,
            ),
            (
                RI_MOUSE_RIGHT_BUTTON_DOWN,
                RI_MOUSE_RIGHT_BUTTON_UP,
                Paw::Right,
            ),
            (
                RI_MOUSE_MIDDLE_BUTTON_DOWN,
                RI_MOUSE_MIDDLE_BUTTON_UP,
                Paw::Both,
            ),
        ] {
            let mut tap = Sample::default();
            tap.record(down, false);
            tap.record(up, false);
            let input = tap.combine(0, false);
            assert!(tap.active && input.pressed && !input.held);
            assert_eq!(input.paw, paw);
            let held = Sample::default().combine(down, false);
            assert!(held.held && !held.pressed);
            assert_eq!(held.paw, paw);
            let mut release = Sample::default();
            release.record(up, false);
            assert!(release.active && !release.combine(0, false).pressed);
        }
    }

    #[test]
    fn left_and_right_together_raise_both_paws() {
        let mut sample = Sample::default();
        sample.record(RI_MOUSE_RIGHT_BUTTON_DOWN, false);
        let input = sample.combine(RI_MOUSE_LEFT_BUTTON_DOWN, false);
        assert!(input.held && input.pressed);
        assert_eq!(input.paw, Paw::Both);
    }

    #[test]
    fn detects_visible_standard_wait_and_background_cursors() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{CURSOR_SUPPRESSED, IDC_ARROW, IDC_HAND};
        let mut state = CursorState::default();
        for (id, busy) in [
            (IDC_ARROW, false),
            (IDC_WAIT, true),
            (IDC_APPSTARTING, true),
            (IDC_HAND, false),
        ] {
            let mut info = CURSORINFO {
                flags: CURSOR_SHOWING,
                hCursor: unsafe { LoadCursorW(null_mut(), id) },
                ..Default::default()
            };
            assert!(!info.hCursor.is_null());
            assert_eq!(state.is_busy(&info), busy);
            assert_eq!(state.is_busy(&info), busy);
            info.flags = CURSOR_SUPPRESSED;
            assert!(!state.is_busy(&info));
        }
        let empty = CURSORINFO {
            flags: CURSOR_SHOWING,
            ..Default::default()
        };
        assert!(!state.is_busy(&empty));
    }
}
