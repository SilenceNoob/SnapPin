//! One short-lived screencopy request per output. No portal temp files and
//! no mutation of the clipboard while the user is still choosing a region.
use super::Host;
use crate::desktop::{self, Desktop, Frame, Screen};
use crate::i18n::tr;
use anyhow::{Context, Result, bail, ensure};
use image::{RgbaImage, imageops};
use smithay_client_toolkit::shm::{Shm, raw::RawPool};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, WEnum,
    protocol::{wl_buffer::WlBuffer, wl_output::Transform, wl_shm::Format},
};
use wayland_protocols_wlr::screencopy::v1::client::{
    zwlr_screencopy_frame_v1::{Event, Flags, ZwlrScreencopyFrameV1 as Request},
    zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1 as Manager,
};

pub(super) struct Capture {
    pending: Vec<Pending>,
    frames: Vec<Frame>,
    pub deadline: Instant,
    error: Option<anyhow::Error>,
}

struct Pending {
    screen: Screen,
    request: Request,
    transform: Transform,
    spec: Option<BufferSpec>,
    storage: Option<(WlBuffer, RawPool)>,
    invert: bool,
}

#[derive(Clone, Copy)]
struct BufferSpec {
    width: u32,
    height: u32,
    stride: u32,
    format: Format,
}

impl Drop for Pending {
    fn drop(&mut self) {
        self.request.destroy();
        if let Some((buffer, _)) = self.storage.take() {
            buffer.destroy();
        }
    }
}

impl Capture {
    pub fn start(host: &Host, show_cursor: bool) -> Result<Self> {
        let manager: Manager = host
            .globals
            .bind(&host.qh, 1..=3, ())
            .context(tr::no_screencopy())?;
        let pending: Vec<_> = host
            .outputs
            .iter()
            .map(|o| Pending {
                screen: o.screen,
                transform: o.transform,
                request: manager.capture_output(i32::from(show_cursor), &o.output, &host.qh, ()),
                spec: None,
                storage: None,
                invert: false,
            })
            .collect();
        // The specification keeps all outstanding frames valid.
        manager.destroy();
        ensure!(!pending.is_empty(), tr::no_outputs());
        Ok(Self {
            pending,
            frames: Vec::new(),
            deadline: Instant::now() + Duration::from_secs(5),
            error: None,
        })
    }

    pub fn take_result(&mut self) -> Option<Result<Desktop>> {
        if let Some(e) = self.error.take() {
            return Some(Err(e));
        }
        if self.pending.is_empty() {
            return Some(Ok(Desktop {
                frames: std::mem::take(&mut self.frames),
            }));
        }
        if Instant::now() >= self.deadline {
            return Some(Err(anyhow::anyhow!(tr::capture_timeout())));
        }
        None
    }

    fn event(
        &mut self,
        request: &Request,
        event: Event,
        shm: &Shm,
        qh: &QueueHandle<Host>,
    ) -> Result<()> {
        let Some(i) = self.pending.iter().position(|p| p.request == *request) else {
            return Ok(());
        };
        let p = &mut self.pending[i];
        match event {
            Event::Buffer {
                format,
                width,
                height,
                stride,
            } => {
                let WEnum::Value(format) = format else {
                    bail!(tr::unknown_buffer())
                };
                p.spec = Some(BufferSpec {
                    format,
                    width,
                    height,
                    stride,
                });
                if request.version() < 3 {
                    p.copy(shm, qh)?
                }
            }
            Event::BufferDone => p.copy(shm, qh)?,
            Event::Flags {
                flags: WEnum::Value(flags),
            } => p.invert = flags.contains(Flags::YInvert),
            Event::Ready { .. } => {
                let mut p = self.pending.swap_remove(i);
                let (buffer, mut pool) = p.storage.take().context(tr::missing_memory())?;
                buffer.destroy();
                let spec = p.spec.context(tr::missing_format())?;
                let pixels = spec.decode(pool.mmap(), p.invert, p.transform)?;
                p.screen.pixels = [pixels.width(), pixels.height()];
                self.frames.push(Frame {
                    screen: p.screen,
                    pixels: Arc::new(pixels),
                });
            }
            Event::Failed => bail!(tr::capture_denied()),
            _ => {}
        }
        Ok(())
    }
}

impl Pending {
    fn copy(&mut self, shm: &Shm, qh: &QueueHandle<Host>) -> Result<()> {
        let s = self.spec.context(tr::shared_memory_unsupported())?;
        desktop::check_size(s.width, s.height)?;
        let size = s.stride as usize * s.height as usize;
        ensure!(
            size <= 256 * 1024 * 1024 && s.stride >= s.width * 4,
            tr::bad_buffer_size()
        );
        ensure!(self.storage.is_none(), tr::duplicate_buffer());
        let mut pool = RawPool::new(size, shm)?;
        let buffer = pool.create_buffer(
            0,
            s.width as i32,
            s.height as i32,
            s.stride as i32,
            s.format,
            (),
            qh,
        );
        self.request.copy(&buffer);
        self.storage = Some((buffer, pool));
        Ok(())
    }
}

impl BufferSpec {
    fn decode(self, bytes: &[u8], invert: bool, transform: Transform) -> Result<RgbaImage> {
        use Format::*;
        let (swap, ten_bit) = match self.format {
            Xrgb8888 | Argb8888 => (true, false),
            Xbgr8888 | Abgr8888 => (false, false),
            Xrgb2101010 | Argb2101010 => (true, true),
            Xbgr2101010 | Abgr2101010 => (false, true),
            other => bail!(tr::pixel_format(format_args!("{other:?}"))),
        };
        let (w, h, stride) = (
            self.width as usize,
            self.height as usize,
            self.stride as usize,
        );
        ensure!(
            stride >= w * 4 && bytes.len() >= stride * h,
            tr::incomplete_buffer()
        );
        let mut pixels = RgbaImage::new(self.width, self.height);
        for (y, row) in pixels.as_mut().chunks_exact_mut(w * 4).enumerate() {
            let start = if invert { h - 1 - y } else { y } * stride;
            let src = &bytes[start..start + w * 4];
            for (input, output) in src.chunks_exact(4).zip(row.chunks_exact_mut(4)) {
                let (lo, g, hi) = if ten_bit {
                    let value = u32::from_ne_bytes(input.try_into().unwrap());
                    ((value >> 2) as u8, (value >> 12) as u8, (value >> 22) as u8)
                } else {
                    (input[0], input[1], input[2])
                };
                output.copy_from_slice(&if swap {
                    [hi, g, lo, 255]
                } else {
                    [lo, g, hi, 255]
                });
            }
        }
        Ok(orient(pixels, transform))
    }
}

fn orient(mut im: RgbaImage, t: Transform) -> RgbaImage {
    // Convert from the raw output buffer to the upright desktop. Doing the
    // reflection first reverses the sense of the quarter turns.
    use Transform::*;
    if matches!(t, Flipped | Flipped90 | Flipped180 | Flipped270) {
        imageops::flip_horizontal_in_place(&mut im);
    }
    match t {
        Transform::_90 | Flipped270 => imageops::rotate90(&im),
        Transform::_180 | Flipped180 => {
            imageops::rotate180_in_place(&mut im);
            im
        }
        Transform::_270 | Flipped90 => imageops::rotate270(&im),
        _ => im,
    }
}

wayland_client::delegate_noop!(Host: ignore Manager);
wayland_client::delegate_noop!(Host: ignore WlBuffer);
impl Dispatch<Request, ()> for Host {
    fn event(
        state: &mut Self,
        request: &Request,
        event: Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let Some(capture) = &mut state.capture
            && capture.error.is_none()
            && let Err(err) = capture.event(request, event, &state.shm, qh)
        {
            capture.error = Some(err);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stride_alpha_inversion_and_rotation() {
        let format = BufferSpec {
            width: 1,
            height: 2,
            stride: 8,
            format: Format::Xrgb8888,
        };
        let raw = [1, 2, 3, 0, 99, 99, 99, 99, 4, 5, 6, 0, 99, 99, 99, 99];
        let image = format.decode(&raw, true, Transform::Normal).unwrap();
        assert_eq!(image.get_pixel(0, 0).0, [6, 5, 4, 255]);
        assert_eq!(image.get_pixel(0, 1).0, [3, 2, 1, 255]);
        let rotated = format.decode(&raw, false, Transform::_90).unwrap();
        assert_eq!(rotated.dimensions(), (2, 1));
        assert_eq!(rotated.get_pixel(0, 0).0, [6, 5, 4, 255]);
        assert!(format.decode(&raw[..8], false, Transform::Normal).is_err());
    }

    #[test]
    fn packed_10_bit_channel_order_and_rounding() {
        let rgb = BufferSpec {
            width: 1,
            height: 1,
            stride: 4,
            format: Format::Xrgb2101010,
        };
        let bgr = BufferSpec {
            format: Format::Xbgr2101010,
            ..rgb
        };
        let bits = ((1023u32 << 20) | (512 << 10) | 8).to_ne_bytes();
        for (spec, expected) in [(rgb, [255, 128, 2, 255]), (bgr, [2, 128, 255, 255])] {
            assert_eq!(
                spec.decode(&bits, false, Transform::Normal)
                    .unwrap()
                    .get_pixel(0, 0)
                    .0,
                expected
            );
        }
    }
}
