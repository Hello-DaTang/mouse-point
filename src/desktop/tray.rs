use super::{surface::Surface, TRAY_EVENT};
use mouse_point::motion::{Frame, Point, Pose};
use std::{io, mem::size_of};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::{HWND, POINT},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

pub const TOGGLE: i32 = 1;
pub const RATE: i32 = 2;
pub const EXIT: i32 = 3;
pub const SMALL: i32 = 4;
pub const MEDIUM: i32 = 5;
pub const LARGE: i32 = 6;
pub const MENU: i32 = 7;

pub struct Tray(NOTIFYICONDATAW);

impl Tray {
    pub fn new(hwnd: HWND) -> io::Result<Self> {
        let icon = Surface::icon(Frame {
            center: Point::default(),
            pose: Pose::Idle,
            paw: Default::default(),
            roll_sign: 1.,
            yaw: 0.,
            head_yaw: 0.,
            tail_yaw: 0.,
            stride: 0.,
            phase: 0.,
            look_y: 0.,
        })?;
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
            uCallbackMessage: TRAY_EVENT,
            hIcon: icon,
            ..Default::default()
        };
        for (dst, src) in data
            .szTip
            .iter_mut()
            .zip("Mouse Point · 左键暂停或继续，右键打开菜单".encode_utf16())
        {
            *dst = src;
        }
        let tray = Self(data);
        tray.add()?;
        Ok(tray)
    }

    pub fn add(&self) -> io::Result<()> {
        if unsafe {
            Shell_NotifyIconW(NIM_ADD, &self.0) == 0 && Shell_NotifyIconW(NIM_MODIFY, &self.0) == 0
        } {
            return Err(io::Error::other("无法添加系统托盘图标"));
        }
        Ok(())
    }

    pub fn menu(&self, paused: bool, eco: bool, size: i32) -> i32 {
        let hwnd = self.0.hWnd;
        let mut cursor = POINT::default();
        // SAFETY: all menu labels are static wide strings. Own the menu until
        // TrackPopupMenu returns the selected command (zero for dismiss).
        unsafe {
            if GetCursorPos(&mut cursor) == 0 {
                return 0;
            }
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return 0;
            }
            let item = |id: i32, label, checked: bool| {
                let flag = if checked { MF_CHECKED } else { MF_STRING };
                AppendMenuW(menu, flag, id as usize, label);
            };
            let line = || {
                AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            };
            item(
                TOGGLE,
                if paused {
                    w!("继续")
                } else {
                    w!("暂停并隐藏")
                },
                false,
            );
            item(RATE, w!("省电模式（30 FPS）"), eco);
            line();
            item(SMALL, w!("小"), size == SMALL);
            item(MEDIUM, w!("中"), size == MEDIUM);
            item(LARGE, w!("大"), size == LARGE);
            line();
            item(EXIT, w!("退出 Mouse Point"), false);
            SetForegroundWindow(hwnd);
            let choice = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
                cursor.x,
                cursor.y,
                0,
                hwnd,
                std::ptr::null(),
            );
            PostMessageW(hwnd, WM_NULL, 0, 0);
            DestroyMenu(menu);
            choice
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &self.0);
            DestroyIcon(self.0.hIcon);
        }
    }
}
