//! Win32 uses physical desktop pixels, including negative monitor origins.
//! A common UI scale keeps adjacent edges identical across mixed-DPI displays.
use super::Snapshot;
use crate::i18n::tr;
use crate::{
    desktop::{Desktop, Frame, Screen, check_size},
    raster::Layer,
};
use anyhow::{Context, Result, ensure};
use egui::{Pos2, Rect, pos2, vec2};
use std::{
    mem::size_of,
    ptr::{self, null_mut},
    sync::Arc,
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, POINT, RECT, SIZE},
    Graphics::{Dwm::*, Gdi::*},
    System::Console::{ATTACH_PARENT_PROCESS, AttachConsole},
    UI::{HiDpi::GetDpiForSystem, WindowsAndMessaging::*},
};
use winit::{
    event_loop::ActiveEventLoop,
    platform::windows::WindowAttributesExtWindows,
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::{Window, WindowAttributes},
};

pub fn attach_console() {
    // A GUI executable never spawns a terminal. Keep CLI diagnostics when
    // launched from a shell, and leave existing redirected handles alone.
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

fn scale() -> f32 {
    (unsafe { GetDpiForSystem() } as f32 / 96.).clamp(1., 8.)
}
fn point(x: i32, y: i32, dpi: f32) -> Pos2 {
    pos2(x as f32 / dpi, y as f32 / dpi)
}
fn origin(screen: Screen) -> POINT {
    let p = screen.rect.min.to_vec2() * screen.scale();
    POINT {
        x: p.x.round() as i32,
        y: p.y.round() as i32,
    }
}

pub fn screens(el: &ActiveEventLoop) -> Vec<Screen> {
    let dpi = scale();
    let mut outputs = el
        .available_monitors()
        .map(|m| {
            let p = m.position();
            let size = m.size();
            Screen {
                id: 0,
                rect: Rect::from_min_size(
                    point(p.x, p.y, dpi),
                    vec2(size.width as f32, size.height as f32) / dpi,
                ),
                pixels: [size.width, size.height],
            }
        })
        .collect::<Vec<_>>();
    outputs.sort_by(|a, b| {
        a.rect
            .left()
            .total_cmp(&b.rect.left())
            .then_with(|| a.rect.top().total_cmp(&b.rect.top()))
    });
    outputs.dedup();
    for (id, s) in outputs.iter_mut().enumerate() {
        s.id = id as u32 + 1;
    }
    outputs
}

pub fn cursor() -> Option<Pos2> {
    let mut p = POINT::default();
    // SAFETY: the stack value outlives the synchronous call.
    (unsafe { GetCursorPos(&mut p) } != 0).then(|| point(p.x, p.y, scale()))
}

pub fn doctor() -> Result<()> {
    let count = unsafe { GetSystemMetrics(SM_CMONITORS) };
    ensure!(count > 0, tr::disconnected());
    println!("{}", tr::windows_info(count, scale() * 100.));
    println!("{}", tr::windows_ready());
    Ok(())
}

struct Bitmap {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    pixels: *mut u8,
    size: [u32; 2],
}

impl Bitmap {
    fn new(size: [u32; 2]) -> Result<Self> {
        let [w, h] = size;
        check_size(w, h)?;
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = null_mut();
        // SAFETY: 32-bit top-down DIB has tightly packed rows. The DC and
        // selected bitmap are owned by this object, on this thread only.
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            ensure!(!dc.is_null(), tr::device_failed());
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut pixels, null_mut(), 0);
            if bitmap.is_null() {
                DeleteDC(dc);
                anyhow::bail!(tr::bitmap_size(w, h));
            }
            let previous = SelectObject(dc, bitmap);
            if previous.is_null() {
                DeleteObject(bitmap);
                DeleteDC(dc);
                anyhow::bail!(tr::init_bitmap());
            }
            Ok(Self {
                dc,
                bitmap,
                previous,
                pixels: pixels.cast(),
                size,
            })
        }
    }

    fn bytes(&mut self) -> &mut [u8] {
        // SAFETY: GDI writes have completed before we access the memory.
        // The DIB allocation remains live for the duration of this borrow.
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(
                self.pixels,
                self.size[0] as usize * self.size[1] as usize * 4,
            )
        }
    }
}

impl Drop for Bitmap {
    fn drop(&mut self) {
        // SAFETY: restore the stock object before destroying our bitmap.
        unsafe {
            SelectObject(self.dc, self.previous);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

fn draw_cursor(dc: HDC, at: POINT) {
    let mut cursor = CURSORINFO {
        cbSize: size_of::<CURSORINFO>() as u32,
        ..Default::default()
    };
    let mut icon = ICONINFO::default();
    // SAFETY: GetIconInfo returns owned bitmaps but the cursor is shared.
    unsafe {
        if GetCursorInfo(&mut cursor) != 0
            && cursor.flags & CURSOR_SHOWING != 0
            && GetIconInfo(cursor.hCursor, &mut icon) != 0
        {
            DrawIconEx(
                dc,
                cursor.ptScreenPos.x - at.x - icon.xHotspot as i32,
                cursor.ptScreenPos.y - at.y - icon.yHotspot as i32,
                cursor.hCursor,
                0,
                0,
                0,
                null_mut(),
                DI_NORMAL,
            );
            for handle in [icon.hbmMask, icon.hbmColor] {
                if !handle.is_null() {
                    DeleteObject(handle);
                }
            }
        }
    }
}

struct Candidates {
    dpi: f32,
    rects: Vec<Rect>,
}
unsafe extern "system" fn enumerate(window: HWND, param: LPARAM) -> i32 {
    // SAFETY: EnumWindows is synchronous and param refers to the caller's
    // Candidates. We only inspect geometry, never window text or contents.
    unsafe {
        let list = &mut *(param as *mut Candidates);
        let mut pid = 0;
        GetWindowThreadProcessId(window, &mut pid);
        if pid == std::process::id()
            || IsWindowVisible(window) == 0
            || IsIconic(window) != 0
            || GetShellWindow() == window
        {
            return 1;
        }
        let mut hidden = 0u32;
        DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED as u32,
            ptr::addr_of_mut!(hidden).cast(),
            size_of::<u32>() as u32,
        );
        if hidden != 0 {
            return 1;
        }
        let mut r = RECT::default();
        if DwmGetWindowAttribute(
            window,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            ptr::addr_of_mut!(r).cast(),
            size_of::<RECT>() as u32,
        ) < 0
            && GetWindowRect(window, &mut r) == 0
        {
            return 1;
        }
        let rect = Rect::from_min_max(
            point(r.left, r.top, list.dpi),
            point(r.right, r.bottom, list.dpi),
        );
        if rect.width() > 12. && rect.height() > 12. {
            list.rects.push(rect);
        }
    }
    1
}

pub fn capture(screens: Vec<Screen>, pointer: bool, smart: bool) -> Result<Snapshot> {
    let mut candidates = Candidates {
        dpi: scale(),
        rects: vec![],
    };
    // SAFETY: the enumerator never stores the pointer. Wait for the DWM to
    // finish removing SnapPin's previous windows before reading the display.
    unsafe {
        DwmFlush();
        if smart {
            EnumWindows(Some(enumerate), ptr::addr_of_mut!(candidates) as LPARAM);
        }
    }
    let mut frames = Vec::new();
    for screen in screens {
        let at = origin(screen);
        let [w, h] = screen.pixels;
        let mut image = Bitmap::new(screen.pixels)?;
        // SAFETY: the screen DC is valid until ReleaseDC. Copy the display
        // including other applications' layered windows, then release it.
        unsafe {
            let source = GetDC(null_mut());
            ensure!(!source.is_null(), tr::read_desktop());
            let ok = BitBlt(
                image.dc,
                0,
                0,
                w as i32,
                h as i32,
                source,
                at.x,
                at.y,
                SRCCOPY | CAPTUREBLT,
            );
            ReleaseDC(null_mut(), source);
            ensure!(ok != 0, tr::capture_display());
        }
        if pointer {
            draw_cursor(image.dc, at);
        }
        let mut pixels = image.bytes().to_vec();
        for rgba in pixels.chunks_exact_mut(4) {
            rgba.swap(0, 2);
            rgba[3] = 255;
        }
        let pixels = image::RgbaImage::from_raw(w, h, pixels).context(tr::bad_pixels())?;
        frames.push(Frame {
            screen,
            pixels: Arc::new(pixels),
        });
    }
    Ok(Snapshot {
        desktop: Desktop { frames },
        candidates: candidates.rects,
    })
}

pub fn attributes(attributes: WindowAttributes) -> WindowAttributes {
    attributes
        .with_skip_taskbar(true)
        .with_undecorated_shadow(false)
}

pub struct Surface {
    window: HWND,
    bitmap: Option<Bitmap>,
    visible: bool,
}
impl Surface {
    pub fn new(window: &Window, interactive: bool) -> Result<Self> {
        let RawWindowHandle::Win32(handle) = window.window_handle()?.as_raw() else {
            anyhow::bail!(tr::bad_window())
        };
        let hwnd = handle.hwnd.get() as HWND;
        // SAFETY: winit owns this HWND and keeps it alive until after Surface.
        unsafe {
            let mut style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            style |= WS_EX_LAYERED | WS_EX_TOOLWINDOW;
            style &= !WS_EX_APPWINDOW;
            if !interactive {
                style |= WS_EX_TRANSPARENT | WS_EX_NOACTIVATE;
            }
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style as isize);
        }
        Ok(Self {
            window: hwnd,
            bitmap: None,
            visible: false,
        })
    }

    pub fn paint(&mut self, layer: &Layer) -> Result<()> {
        let screen = layer.screen;
        let [w, h] = screen.pixels;
        if self.bitmap.as_ref().is_none_or(|b| b.size != screen.pixels) {
            self.bitmap = Some(Bitmap::new(screen.pixels)?);
        }
        let bitmap = self.bitmap.as_mut().unwrap();
        for (dst, src) in bitmap.bytes().chunks_exact_mut(4).zip(&layer.pixels) {
            // Windows passes through pixels with zero alpha, including the
            // small hit bridge between a pin and its toolbar.
            dst.copy_from_slice(&[
                src.b(),
                src.g(),
                src.r(),
                src.a().max(u8::from(layer.interactive)),
            ]);
        }
        let at = origin(screen);
        let size = SIZE {
            cx: w as i32,
            cy: h as i32,
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        // SAFETY: all geometry and bitmap data is valid for the call. ULW
        // updates size, position, and contents as one operation.
        unsafe {
            if UpdateLayeredWindow(
                self.window,
                null_mut(),
                &at,
                &size,
                bitmap.dc,
                &POINT::default(),
                0,
                &blend,
                ULW_ALPHA,
            ) == 0
            {
                return Err(std::io::Error::last_os_error()).context(tr::transparent_failed());
            }
            if !self.visible {
                SetWindowPos(
                    self.window,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_SHOWWINDOW | SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE,
                );
                self.visible = true;
            }
        }
        Ok(())
    }
    pub fn focus(&self) {
        unsafe {
            SetForegroundWindow(self.window);
        }
    }
    pub fn hide(&self) {
        unsafe {
            ShowWindow(self.window, SW_HIDE);
        }
    }
}
