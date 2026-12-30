//! AppKit windows are positioned in points, Core Graphics display coordinates
//! start at the upper left. ScreenCaptureKit delivers backing-resolution pixels.
use super::Snapshot;
use crate::i18n::tr;
use crate::{
    desktop::{Desktop, Frame, Screen, check_size},
    raster::Layer,
};
use anyhow::{Context, Result, ensure};
use block2::RcBlock;
use egui::{Pos2, Rect, pos2, vec2};
use image::RgbaImage;
use objc2::{AnyThread, MainThreadMarker, rc::Retained, runtime::AnyObject};
use objc2_app_kit::{
    NSApplication, NSEvent, NSStatusWindowLevel, NSView, NSWindow, NSWindowCollectionBehavior,
};
use objc2_core_foundation::{CFData, CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGBitmapInfo, CGColorRenderingIntent, CGColorSpace, CGContext,
    CGDataProvider, CGDisplayBounds, CGImage, CGImageAlphaInfo, CGMainDisplayID,
    CGPreflightScreenCaptureAccess, CGRequestScreenCaptureAccess, kCGColorSpaceSRGB,
};
use objc2_foundation::{NSArray, NSError};
use objc2_quartz_core::{CALayer, CATransaction};
use objc2_screen_capture_kit::{
    SCContentFilter, SCScreenshotManager, SCShareableContent, SCStreamConfiguration,
};
use std::{
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};
use winit::{
    event_loop::ActiveEventLoop,
    platform::macos::{MonitorHandleExtMacOS, WindowAttributesExtMacOS},
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::{Window, WindowAttributes},
};

fn rect(bounds: CGRect) -> Rect {
    Rect::from_min_size(
        pos2(bounds.origin.x as f32, bounds.origin.y as f32),
        vec2(bounds.size.width as f32, bounds.size.height as f32),
    )
}

fn main_height() -> f64 {
    CGDisplayBounds(CGMainDisplayID()).size.height
}

pub fn screens(el: &ActiveEventLoop) -> Vec<Screen> {
    let mut screens = el
        .available_monitors()
        .filter_map(|monitor| {
            let id = monitor.native_id();
            let rect = rect(CGDisplayBounds(id));
            let physical = rect.size() * monitor.scale_factor() as f32;
            let pixels = [physical.x.round() as u32, physical.y.round() as u32];
            (!pixels.contains(&0)).then_some(Screen { id, rect, pixels })
        })
        .collect::<Vec<_>>();
    screens.sort_by_key(|screen| screen.id);
    screens
}

pub fn cursor() -> Option<Pos2> {
    let p = NSEvent::mouseLocation();
    Some(pos2(p.x as f32, (main_height() - p.y) as f32))
}

pub fn doctor() -> Result<()> {
    let bounds = CGDisplayBounds(CGMainDisplayID()).size;
    ensure!(bounds.width > 0., tr::disconnected());
    println!("{}", tr::mac_info(bounds.width, bounds.height));
    if CGPreflightScreenCaptureAccess() {
        println!("{}", tr::mac_ready());
    } else {
        println!("{}", tr::mac_no_access(tr::mac_access()));
    }
    Ok(())
}

pub fn request_access() -> Result<()> {
    ensure!(
        CGPreflightScreenCaptureAccess() || CGRequestScreenCaptureAccess(),
        tr::mac_access()
    );
    Ok(())
}

// Keep objc2 objects inside their originating callbacks. Only RGBA frames,
// geometry and errors cross the channel to the capture worker.
type Pending = mpsc::Receiver<Result<Frame>>;
pub(super) fn capture(screens: Vec<Screen>, pointer: bool, smart: bool) -> Result<Snapshot> {
    let deadline = Instant::now() + Duration::from_secs(14);
    let left = || deadline.saturating_duration_since(Instant::now());
    let (tx, rx) = mpsc::channel();
    let callback = RcBlock::new(
        move |content: *mut SCShareableContent, error: *mut NSError| {
            // SAFETY: ScreenCaptureKit supplies valid objects for this callback's duration.
            let result = unsafe { content.as_ref() }
                .with_context(|| sc_error(unsafe { error.as_ref() }))
                .and_then(|content| start_capture(content, &screens, pointer, smart));
            let _ = tx.send(result);
        },
    );
    // SAFETY: copied escaping block, captures only immutable Rust data and an owned sender.
    unsafe {
        SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(
            false, true, &callback,
        );
    }
    drop(callback);
    let (candidates, pending) = rx.recv_timeout(left()).context(tr::displays_timeout())??;
    let mut frames = Vec::with_capacity(pending.len());
    for reply in pending {
        frames.push(reply.recv_timeout(left()).context(tr::read_timeout())??);
    }
    Ok(Snapshot {
        desktop: Desktop { frames },
        candidates,
    })
}

fn sc_error(error: Option<&NSError>) -> String {
    error.map_or_else(
        || tr::mac_access().to_owned(),
        |err| format!("ScreenCaptureKit · {}", err.localizedDescription()),
    )
}

fn start_capture(
    content: &SCShareableContent,
    screens: &[Screen],
    pointer: bool,
    smart: bool,
) -> Result<(Vec<Rect>, Vec<Pending>)> {
    let mut candidates = Vec::new();
    let mut excluded = Vec::new();
    let mut pending = Vec::with_capacity(screens.len());
    // SAFETY: the SCShareableContent snapshot retains the arrays and their
    // elements. Inspect them synchronously before returning from the block.
    unsafe {
        for window in content.windows().iter() {
            if window
                .owningApplication()
                .is_some_and(|app| app.processID() as u32 == std::process::id())
            {
                excluded.push(window);
            } else if smart && window.isOnScreen() && window.windowLayer() == 0 {
                let area = rect(window.frame());
                if area.width() >= 8. && area.height() >= 8. {
                    candidates.push(area);
                }
            }
        }
    }
    let excluded = NSArray::from_retained_slice(&excluded);
    let displays = unsafe { content.displays() };
    for &screen in screens {
        let [w, h] = screen.pixels;
        check_size(w, h)?;
        let display = displays
            .iter()
            .find(|display| unsafe { display.displayID() } == screen.id)
            .context(tr::lost_display())?;
        let (tx, rx) = mpsc::channel();
        let response = RcBlock::new(move |image: *mut CGImage, error: *mut NSError| {
            // SAFETY: both arguments are borrowed only for the duration of the callback.
            let result = unsafe { image.as_ref() }
                .with_context(|| sc_error(unsafe { error.as_ref() }))
                .and_then(|image| convert(image, screen));
            let _ = tx.send(result);
        });
        // SAFETY: use valid display and window objects from this snapshot.
        // The system retains the filter, configuration and completion block.
        unsafe {
            let filter = SCContentFilter::initWithDisplay_excludingWindows(
                SCContentFilter::alloc(),
                &display,
                &excluded,
            );
            let config = SCStreamConfiguration::new();
            config.setWidth(w as usize);
            config.setHeight(h as usize);
            config.setShowsCursor(pointer);
            SCScreenshotManager::captureImageWithFilter_configuration_completionHandler(
                &filter,
                &config,
                Some(&response),
            );
        }
        pending.push(rx);
    }
    Ok((candidates, pending))
}

fn convert(image: &CGImage, screen: Screen) -> Result<Frame> {
    let [w, h] = screen.pixels;
    let (width, height) = (w as usize, h as usize);
    ensure!(
        CGImage::width(Some(image)) == width && CGImage::height(Some(image)) == height,
        tr::resolution_changed()
    );
    let mut pixels = RgbaImage::new(w, h);
    let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))
        .context(tr::srgb_unavailable())?;
    // SAFETY: the context borrows exactly height rows in this checked, tightly
    // packed allocation. It is released before the Vec is accessed again.
    let context = unsafe {
        CGBitmapContextCreate(
            pixels.as_mut_ptr().cast(),
            width,
            height,
            8,
            width * 4,
            Some(&space),
            CGImageAlphaInfo::PremultipliedLast.0,
        )
    }
    .context(tr::capture_bitmap())?;
    let bounds = CGRect::new(CGPoint::ZERO, CGSize::new(width as f64, height as f64));
    CGContext::draw_image(Some(&context), bounds, Some(image));
    drop(context);
    for pixel in pixels.pixels_mut() {
        let a = u16::from(pixel[3]);
        if a != 0 && a != 255 {
            for c in &mut pixel.0[..3] {
                *c = ((u16::from(*c) * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    Ok(Frame {
        screen,
        pixels: Arc::new(pixels),
    })
}

pub fn attributes(attrs: WindowAttributes) -> WindowAttributes {
    attrs
        .with_transparent(true)
        .with_has_shadow(false)
        .with_accepts_first_mouse(true)
        .with_movable_by_window_background(false)
}

fn layer_image(frame: &Layer) -> Result<CFRetained<CGImage>> {
    let [w, h] = frame.screen.pixels.map(|value| value as usize);
    ensure!(w * h == frame.pixels.len(), tr::layer_size());
    // SAFETY: egui Color32 is repr(C), one [u8; 4] in premultiplied RGBA
    // order. CFData copies the slice before the layer outlives the frame.
    let bytes = unsafe {
        std::slice::from_raw_parts(frame.pixels.as_ptr().cast::<u8>(), frame.pixels.len() * 4)
    };
    let data = CFData::from_bytes(bytes);
    let provider = CGDataProvider::with_cf_data(Some(&data)).context(tr::layer_data())?;
    let space =
        CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB })).context(tr::layer_color())?;
    // SAFETY: the copied provider contains all h tightly packed rows,
    // with four components per pixel and no custom decode table.
    unsafe {
        CGImage::new(
            w,
            h,
            8,
            32,
            w * 4,
            Some(&space),
            CGBitmapInfo(CGImageAlphaInfo::PremultipliedLast.0),
            Some(&provider),
            std::ptr::null(),
            false,
            CGColorRenderingIntent::RenderingIntentDefault,
        )
    }
    .context(tr::layer_image())
}

pub struct Surface {
    window: Retained<NSWindow>,
    layer: Retained<CALayer>,
    visible: bool,
}

impl Surface {
    pub fn new(window: &Window, interactive: bool) -> Result<Self> {
        let RawWindowHandle::AppKit(handle) = window.window_handle()?.as_raw() else {
            anyhow::bail!(tr::appkit_window());
        };
        // SAFETY: called on the main thread, and the owning winit Window
        // outlives this surface. Retain the NSWindow and use a child layer
        // so NSView redraws do not erase the presented image.
        let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
        let window = view.window().context(tr::native_window())?;
        window.setOpaque(false);
        window.setIgnoresMouseEvents(!interactive);
        window.setHidesOnDeactivate(false);
        window.setLevel(NSStatusWindowLevel + 1);
        window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle
                | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );
        view.setWantsLayer(true);
        let layer = CALayer::layer();
        view.layer()
            .context(tr::native_layer())?
            .addSublayer(&layer);
        Ok(Self {
            window,
            layer,
            visible: false,
        })
    }

    pub fn paint(&mut self, frame: &Layer) -> Result<()> {
        let image = layer_image(frame)?;
        let r = frame.screen.rect;
        let origin = CGPoint::new(r.left() as f64, main_height() - r.bottom() as f64);
        let size = CGSize::new(r.width() as f64, r.height() as f64);
        let bounds = CGRect::new(origin, size);
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        if self.window.frame() != bounds {
            self.window.setFrame_display(bounds, false);
        }
        self.layer.setFrame(CGRect::new(CGPoint::ZERO, size));
        self.layer.setContentsScale(frame.screen.scale().x as f64);
        // SAFETY: CGImage is a supported contents object. The layer retains
        // it, which also keeps the copied CFData alive after this returns.
        unsafe {
            self.layer
                .setContents(Some(&*((&*image as *const CGImage).cast::<AnyObject>())));
        }
        CATransaction::commit();
        if !self.visible {
            self.window.orderFrontRegardless();
            self.visible = true;
        }
        Ok(())
    }

    pub fn focus(&self) {
        let mtm = MainThreadMarker::new().expect("native UI thread");
        let app = NSApplication::sharedApplication(mtm);
        app.activate();
        self.window.makeKeyAndOrderFront(None);
    }

    pub fn hide(&self) {
        self.window.orderOut(None);
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        self.layer.removeFromSuperlayer();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Color32;

    #[test]
    fn image_round_trip_keeps_row_order_alpha_and_srgb() {
        let screen = Screen {
            id: 1,
            rect: Rect::from_min_size(pos2(-1., -1.), vec2(1., 1.)),
            pixels: [2, 2],
        };
        let layer = Layer {
            screen,
            interactive: true,
            pixels: vec![
                Color32::RED,
                Color32::GREEN,
                Color32::BLUE,
                Color32::from_rgba_premultiplied(128, 0, 0, 128),
            ],
        };
        let image = layer_image(&layer).unwrap();
        drop(layer);
        let result = convert(&image, screen).unwrap();
        assert_eq!(
            result.pixels.as_raw(),
            &[
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 0, 0, 128
            ]
        );
        assert!(
            convert(
                &image,
                Screen {
                    pixels: [2, 3],
                    ..screen
                }
            )
            .is_err()
        );
    }
}
