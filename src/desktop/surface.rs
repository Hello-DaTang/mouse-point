//! One persistent, top-down 32-bit DIB. Replace only on a size or DPI change.
use mouse_point::{art, motion::Frame};
use std::{io, mem::size_of, ptr::null_mut, slice};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, SIZE},
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::{
        CreateIconIndirect, UpdateLayeredWindow, HICON, ICONINFO, ULW_ALPHA,
    },
};

pub struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    pixels: *mut u8,
    pub side: i32,
}

impl Surface {
    pub fn new(side: i32) -> io::Result<Self> {
        assert!((16..=512).contains(&side));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: side,
                biHeight: -side,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: both objects are owned by this thread. On success the DC holds
        // the selected DIB until Drop restores the original bitmap.
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return Err(io::Error::last_os_error());
            }
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() {
                let e = io::Error::last_os_error();
                DeleteDC(dc);
                return Err(e);
            }
            bits.cast::<u8>().write_bytes(0, (side * side * 4) as usize);
            let previous = SelectObject(dc, bitmap);
            if previous.is_null() {
                let e = io::Error::last_os_error();
                DeleteObject(bitmap);
                DeleteDC(dc);
                return Err(e);
            }
            Ok(Self {
                dc,
                bitmap,
                previous,
                pixels: bits.cast(),
                side,
            })
        }
    }

    fn paint(&mut self, frame: Frame, face_only: bool) {
        // SAFETY: 32-bit DIB scanlines have no padding. We never draw into
        // this bitmap via GDI, and no slice escapes this mutable borrow.
        let buf =
            unsafe { slice::from_raw_parts_mut(self.pixels, (self.side * self.side * 4) as usize) };
        art::render(buf, self.side as u32, frame, face_only);
    }

    pub fn present(&mut self, hwnd: HWND, frame: Frame) -> io::Result<()> {
        self.paint(frame, false);
        let pos = POINT {
            x: frame.center.x.round() as i32 - self.side / 2,
            y: frame.center.y.round() as i32 - self.side / 2,
        };
        let size = SIZE {
            cx: self.side,
            cy: self.side,
        };
        let alpha = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        // SAFETY: all parameters and the selected DIB outlive this synchronous copy.
        unsafe {
            if UpdateLayeredWindow(
                hwnd,
                null_mut(),
                &pos,
                &size,
                self.dc,
                &POINT::default(),
                0,
                &alpha,
                ULW_ALPHA,
            ) == 0
            {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }

    pub fn icon(frame: Frame) -> io::Result<HICON> {
        let mut image = Self::new(32)?;
        image.paint(frame, true);
        // SAFETY: CreateIconIndirect makes its own copy of both bitmaps.
        unsafe {
            SelectObject(image.dc, image.previous);
            let mask = CreateBitmap(32, 32, 1, 1, [0u8; 128].as_ptr().cast());
            if mask.is_null() {
                return Err(io::Error::last_os_error());
            }
            let info = ICONINFO {
                fIcon: 1,
                hbmMask: mask,
                hbmColor: image.bitmap,
                ..Default::default()
            };
            let icon = CreateIconIndirect(&info);
            let result = if icon.is_null() {
                Err(io::Error::last_os_error())
            } else {
                Ok(icon)
            };
            DeleteObject(mask);
            result
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}
