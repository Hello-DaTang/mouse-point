//! Single-threaded Win32 host. Window callbacks never borrow the animation
//! or its DIB, even when the shell runs a nested popup-menu message loop.
mod input;
#[cfg(test)]
mod profile;
mod surface;
mod tray;

use mouse_point::motion::{Bounds, Cat, Frame, Point, Pose};
use std::{
    cell::Cell,
    io,
    mem::size_of,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use surface::Surface;
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{LibraryLoader::GetModuleHandleW, Threading::*},
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
};

const TRAY_EVENT: u32 = WM_APP + 1;
const COMMAND: u32 = WM_APP + 2;
const RESTORE_TRAY: u32 = WM_APP + 3;
const RETRY_ICON: usize = 1;

thread_local! { static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) }; }

pub fn show_error(error: &io::Error) {
    let text: Vec<u16> = format!("Mouse Point 无法继续运行。\n{error}\0")
        .encode_utf16()
        .collect();
    unsafe {
        MessageBoxW(
            null_mut(),
            text.as_ptr(),
            w!("Mouse Point"),
            MB_OK | MB_ICONERROR,
        );
    }
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_INPUT => {
            input::record(lp);
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        WM_NCHITTEST => return HTTRANSPARENT as LRESULT,
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        TRAY_EVENT => {
            let command = match lp as u32 {
                WM_LBUTTONUP => tray::TOGGLE,
                WM_RBUTTONUP | WM_CONTEXTMENU => tray::MENU,
                _ => return 0,
            };
            PostMessageW(hwnd, COMMAND, command as usize, 0);
        }
        WM_TIMER if wp == RETRY_ICON => {
            KillTimer(hwnd, RETRY_ICON);
            PostMessageW(hwnd, RESTORE_TRAY, 0, 0);
        }
        WM_CLOSE | WM_DESTROY => PostQuitMessage(0),
        _ if msg != 0 && msg == TASKBAR_CREATED.get() => {
            PostMessageW(hwnd, RESTORE_TRAY, 0, 0);
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}

struct Window(HWND);
impl Window {
    fn create() -> io::Result<Self> {
        // SAFETY: the class name lives for the process lifetime. The window
        // and all callbacks share a single GUI thread.
        unsafe {
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            TASKBAR_CREATED.set(RegisterWindowMessageW(w!("TaskbarCreated")));
            let name = w!("MousePoint.Overlay");
            let instance = GetModuleHandleW(null());
            let class = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: instance,
                lpszClassName: name,
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return Err(io::Error::last_os_error());
            }
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOPMOST
                    | WS_EX_TOOLWINDOW,
                name,
                w!("Mouse Point"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            if hwnd.is_null() {
                return Err(io::Error::last_os_error());
            }
            Ok(Self(hwnd))
        }
    }

    fn show(&self, visible: bool) {
        unsafe {
            ShowWindow(self.0, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
        }
    }
}

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

fn clock() -> io::Result<Handle> {
    // Use a per-process one-shot timer, never a global timer resolution change.
    for flags in [CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, 0] {
        let timer = unsafe { CreateWaitableTimerExW(null(), null(), flags, TIMER_ALL_ACCESS) };
        if !timer.is_null() {
            return Ok(Handle(timer));
        }
    }
    Err(io::Error::last_os_error())
}

fn arm(timer: HANDLE, next: Instant) -> io::Result<()> {
    let remaining = next.saturating_duration_since(Instant::now());
    let ticks = -((remaining.as_nanos() / 100).max(1) as i64);
    if unsafe { SetWaitableTimer(timer, &ticks, 0, None, null(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn monitor(pointer: POINT, mode: i32) -> io::Result<(i32, Bounds)> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let mut dpi = 96;
    unsafe {
        let hmon = MonitorFromPoint(pointer, MONITOR_DEFAULTTONEAREST);
        if GetMonitorInfoW(hmon, &mut info) == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut y = 96;
        if GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi, &mut y) < 0 {
            dpi = 96;
        }
    }
    let logical = match mode {
        tray::SMALL => 56,
        tray::LARGE => 112,
        _ => 80,
    };
    let r = info.rcMonitor;
    let side = ((logical * dpi + 48) / 96) as i32;
    let side = side
        .min(r.right - r.left)
        .min(r.bottom - r.top)
        .clamp(16, 512);
    let inset = side / 2;
    let bounds = Bounds {
        left: (r.left + inset) as f32,
        right: (r.right - side + inset).max(r.left + inset) as f32,
        top: (r.top + inset) as f32,
        bottom: (r.bottom - side + inset).max(r.top + inset) as f32,
    };
    Ok((side, bounds))
}

#[derive(Default)]
struct Scene {
    cursor_state: input::CursorState,
    cat: Option<Cat>,
    surface: Option<Surface>,
    last_frame: Option<Frame>,
    visible: bool,
}

impl Scene {
    fn hide(&mut self, window: &Window) {
        if self.visible {
            window.show(false);
        }
        self.visible = false;
        self.cat = None;
        self.last_frame = None;
    }

    fn update(&mut self, window: &Window, mode: i32, dt: f32, eco: bool) -> io::Result<u32> {
        let events = input::PENDING.take();
        let Some((cursor, busy)) = self.cursor_state.read() else {
            // Secure desktop, lock screen or a session switch.
            self.hide(window);
            return Ok(4);
        };
        let pointer = Point {
            x: cursor.x as f32,
            y: cursor.y as f32,
        };
        let Ok((side, bounds)) = monitor(cursor, mode) else {
            // A hot-plug may invalidate the monitor between the two queries.
            self.hide(window);
            return Ok(4);
        };
        let cat = self.cat.get_or_insert_with(|| Cat::new(pointer));
        let input = events.input(busy);
        let frame = cat.step_with_input(dt, pointer, bounds, side as f32, input);
        if self.surface.as_ref().map(|v| v.side) != Some(side) {
            self.surface = Some(Surface::new(side)?);
        } else if input.held
            && frame.pose == Pose::Pounce
            && frame.phase == 0.5
            && self.last_frame == Some(frame)
            && !events.active
        {
            // A stationary held paw needs no repaint. Dragging or releasing
            // wakes the timer through WM_INPUT, just as it does during sleep.
            return Ok(12);
        }
        self.surface.as_mut().unwrap().present(window.0, frame)?;
        self.last_frame = Some(frame);
        if !self.visible {
            window.show(true);
            self.visible = true;
        }
        Ok(match frame.pose {
            Pose::Sleep => 4,
            Pose::Idle if !cat.is_turning() => 12,
            _ if eco => 30,
            _ => 60,
        })
    }
}

pub fn run() -> io::Result<()> {
    let lock = unsafe { CreateMutexW(null(), 0, w!("Local\\MousePoint.SingleInstance")) };
    if lock.is_null() {
        return Err(io::Error::last_os_error());
    }
    let exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    let _lock = Handle(lock);
    if exists {
        return Ok(());
    }
    let window = Window::create()?;
    let tray = tray::Tray::new(window.0)?;
    let timer = clock()?;
    let mut scene = Scene::default();
    let mut paused = false;
    let mut eco = false;
    let mut mode = tray::MEDIUM;
    let mut last = Instant::now();
    let mut next = last;
    let mut fps = 60;
    let mut timer_fired = false;
    input::listen(window.0, true)?;
    loop {
        // Cap message batches so a high-polling-rate mouse cannot starve rendering.
        for _ in 0..128 {
            let mut msg = MSG::default();
            if unsafe { PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) } == 0 {
                break;
            }
            match msg.message {
                WM_QUIT => return Ok(()),
                RESTORE_TRAY => {
                    // Explorer can broadcast TaskbarCreated before its tray is ready.
                    if let Err(e) = tray.add() {
                        if unsafe { SetTimer(window.0, RETRY_ICON, 1500, None) } == 0 {
                            return Err(e);
                        }
                    }
                }
                COMMAND => {
                    let mut id = msg.wParam as i32;
                    if id == tray::MENU {
                        id = tray.menu(paused, eco, mode);
                        input::PENDING.take();
                    }
                    match id {
                        tray::TOGGLE => {
                            paused = !paused;
                            input::listen(window.0, !paused)?;
                            if paused {
                                scene.hide(&window);
                                unsafe {
                                    CancelWaitableTimer(timer.0);
                                }
                            }
                        }
                        tray::EXIT => return Ok(()),
                        tray::RATE => eco = !eco,
                        tray::SMALL..=tray::LARGE => mode = id,
                        _ => {}
                    }
                    next = Instant::now();
                    last = next;
                }
                _ => unsafe {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                },
            }
        }
        let now = Instant::now();
        let wake = fps <= 12 && input::PENDING.get().active;
        // A single input packet wakes a nap, but even an 8000 Hz mouse
        // must not turn the idle animation into an unbounded render loop.
        if wake && !paused && !timer_fired {
            let earliest = last + Duration::from_secs_f64(1. / if eco { 30. } else { 60. });
            if earliest < next {
                next = earliest;
                if now < next {
                    arm(timer.0, next)?;
                }
            }
        }
        if !paused && (now >= next || timer_fired) {
            let elapsed = now.duration_since(last).as_secs_f32();
            let dt = if wake { elapsed.min(1. / 30.) } else { elapsed };
            fps = scene.update(&window, mode, dt, eco)?;
            last = now;
            next = now + Duration::from_secs_f64(1. / fps as f64);
            arm(timer.0, next)?;
        }
        let count = if paused { 0 } else { 1 };
        let result = unsafe {
            MsgWaitForMultipleObjectsEx(count, &timer.0, INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE)
        };
        // An auto-reset timer can signal just before our Instant deadline.
        // Consume the signal exactly once, even on a coarse system clock.
        timer_fired = !paused && result == WAIT_OBJECT_0;
        if result == WAIT_FAILED {
            return Err(io::Error::last_os_error());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_overlay_presents_without_taking_focus_or_clicks() -> io::Result<()> {
        let window = Window::create()?;
        let at = POINT { x: 120, y: 100 };
        let (side, bounds) = monitor(at, tray::MEDIUM)?;
        let pointer = Point { x: 120., y: 100. };
        let mut frame = Cat::new(pointer).step(0., pointer, bounds, side as f32, false, false);
        frame.center = pointer;
        let mut surface = Surface::new(side)?;
        surface.present(window.0, frame)?;
        window.show(true);
        unsafe {
            let flags = GetWindowLongPtrW(window.0, GWL_EXSTYLE) as u32;
            let required = WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED;
            assert_eq!(flags & required, required);
            assert_ne!(GetForegroundWindow(), window.0);
            assert_ne!(WindowFromPoint(at), window.0);
            assert_eq!(
                SendMessageW(window.0, WM_NCHITTEST, 0, 0),
                HTTRANSPARENT as isize
            );
            let mut rect = RECT::default();
            assert_ne!(GetWindowRect(window.0, &mut rect), 0);
            assert_eq!(
                (rect.right - rect.left, rect.bottom - rect.top),
                (side, side)
            );
            assert_ne!(DestroyIcon(Surface::icon(frame)?), 0);
        }
        input::listen(window.0, true)?;
        input::listen(window.0, false)?;
        let timer = clock()?;
        arm(timer.0, Instant::now() + Duration::from_millis(10))?;
        assert_eq!(unsafe { WaitForSingleObject(timer.0, 2000) }, WAIT_OBJECT_0);
        Ok(())
    }
}
