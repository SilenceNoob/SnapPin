//! Desktop coordinates are logical points. Device pixels only enter at the
//! edges of the capture and rendering pipelines.
use crate::i18n::tr;
use std::sync::Arc;

use anyhow::{Result, ensure};
use egui::{Pos2, Rect, Vec2, vec2};
use image::{RgbaImage, imageops};

/// Limit the largest single image, independent of its encoded file size.
pub const MAX_PIXELS: u64 = 48 * 1024 * 1024;
pub const MAX_SIDE: u32 = 32768;
#[cfg(test)]
use egui::pos2;

pub fn check_size(w: u32, h: u32) -> Result<()> {
    ensure!(w > 0 && h > 0, tr::empty_image());
    ensure!(
        w <= MAX_SIDE && h <= MAX_SIDE && u64::from(w) * u64::from(h) <= MAX_PIXELS,
        tr::too_large(w, h)
    );
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub id: u32,
    pub rect: Rect,
    pub pixels: [u32; 2],
}

impl Screen {
    pub fn scale(self) -> Vec2 {
        vec2(
            self.pixels[0] as f32 / self.rect.width(),
            self.pixels[1] as f32 / self.rect.height(),
        )
    }

    pub fn contains(self, p: Pos2) -> bool {
        self.rect.contains(p) && p.x < self.rect.right() && p.y < self.rect.bottom()
    }

    pub fn to_pixel(self, p: Pos2) -> Vec2 {
        (p - self.rect.min) * self.scale()
    }

    pub fn snap(self, p: Pos2) -> Pos2 {
        self.rect.min + self.to_pixel(p).round() / self.scale()
    }

    /// End points are pixel boundaries, so the right and bottom edges may
    /// equal the buffer size. Adjacent crops share one rounded edge.
    fn edges(self, rect: Rect) -> [u32; 4] {
        let edge = |p| self.to_pixel(self.rect.clamp(p)).round();
        let (a, b) = (edge(rect.min), edge(rect.max));
        [a.x as u32, a.y as u32, b.x as u32, b.y as u32]
    }
}

pub fn bounds(screens: &[Screen]) -> Rect {
    screens.iter().fold(Rect::NOTHING, |r, s| r.union(s.rect))
}

pub fn nearest(screens: &[Screen], p: Pos2) -> Screen {
    *screens.iter().find(|s| s.contains(p)).unwrap_or_else(|| {
        screens
            .iter()
            .min_by(|a, b| {
                a.rect
                    .distance_sq_to_pos(p)
                    .total_cmp(&b.rect.distance_sq_to_pos(p))
            })
            .expect("layout must have an output")
    })
}

pub fn keep_inside(rect: Rect, target: Rect) -> Rect {
    let upper = target.max - rect.size().min(target.size());
    Rect::from_min_size(rect.min.max(target.min).min(upper), rect.size())
}

#[derive(Clone)]
pub struct Frame {
    pub screen: Screen,
    pub pixels: Arc<RgbaImage>,
}

impl Frame {
    pub fn sample(&self, p: Pos2) -> [u8; 4] {
        let point = self.screen.to_pixel(p);
        self.pixels
            .get_pixel(
                (point.x as u32).min(self.pixels.width() - 1),
                (point.y as u32).min(self.pixels.height() - 1),
            )
            .0
    }
}

pub struct Desktop {
    pub frames: Vec<Frame>,
}

impl Desktop {
    pub fn frame_at(&self, p: Pos2) -> Option<&Frame> {
        self.frames.iter().find(|f| f.screen.contains(p))
    }

    pub fn extent(&self) -> Rect {
        self.frames
            .iter()
            .fold(Rect::NOTHING, |r, f| r.union(f.screen.rect))
    }

    pub fn size_for(&self, rect: Rect) -> [u32; 2] {
        let mut parts = self
            .frames
            .iter()
            .filter(|f| f.screen.rect.intersect(rect).is_positive());
        let Some(first) = parts.next() else {
            return [0; 2];
        };
        if first.screen.rect.contains_rect(rect) {
            let [x0, y0, x1, y1] = first.screen.edges(rect);
            return [x1 - x0, y1 - y0];
        }
        let scale = parts.fold(first.screen.scale().x, |s, f| s.max(f.screen.scale().x));
        let size = (rect.size() * scale).round();
        [size.x as u32, size.y as u32]
    }

    /// A single-output crop is lossless. For heterogeneous displays we use a
    /// common grid at the highest intersecting density, leaving gaps clear.
    pub fn crop(&self, rect: Rect) -> Result<RgbaImage> {
        let pixels = self.size_for(rect);
        check_size(pixels[0], pixels[1])?;
        let target = Screen {
            rect,
            pixels,
            id: 0,
        };
        let mut composite = None;
        for f in &self.frames {
            let part = rect.intersect(f.screen.rect);
            if !part.is_positive() {
                continue;
            }
            let [x0, y0, x1, y1] = f.screen.edges(part);
            let [u0, v0, u1, v1] = target.edges(part);
            if x1 <= x0 || y1 <= y0 || u1 <= u0 || v1 <= v0 {
                continue;
            }
            let source = imageops::crop_imm(f.pixels.as_ref(), x0, y0, x1 - x0, y1 - y0);
            let piece = if [x1 - x0, y1 - y0] == [u1 - u0, v1 - v0] {
                source.to_image()
            } else {
                imageops::resize(&*source, u1 - u0, v1 - v0, imageops::FilterType::Triangle)
            };
            if part == rect {
                return Ok(piece);
            }
            let dest = composite.get_or_insert_with(|| RgbaImage::new(pixels[0], pixels[1]));
            imageops::replace(dest, &piece, u0.into(), v0.into());
        }
        composite.ok_or_else(|| anyhow::anyhow!(tr::off_screen()))
    }
}

#[cfg(test)]
pub fn frame(origin: Pos2, w: u32, h: u32, scale: f32, rgb: [u8; 3]) -> Frame {
    Frame {
        screen: Screen {
            rect: Rect::from_min_size(origin, vec2(w as f32, h as f32) / scale),
            pixels: [w, h],
            id: 0,
        },
        pixels: Arc::new(RgbaImage::from_pixel(
            w,
            h,
            image::Rgba([rgb[0], rgb[1], rgb[2], 255]),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_pixels_and_boundary_rounding() {
        let mut f = frame(pos2(-8., -4.), 10, 5, 1.25, [1, 2, 3]);
        for (x, y, p) in Arc::make_mut(&mut f.pixels).enumerate_pixels_mut() {
            p.0 = [x as u8, y as u8, 3, 255];
        }
        let screen = f.screen;
        let d = Desktop { frames: vec![f] };
        let r = Rect::from_two_pos(pos2(-1.6, -0.8), pos2(-6.4, -3.2));
        let img = d.crop(r).unwrap();
        assert_eq!(img.dimensions(), (6, 3));
        assert_eq!(img.get_pixel(0, 0).0, [2, 1, 3, 255]);
        assert_eq!(img.get_pixel(5, 2).0, [7, 3, 3, 255]);
        assert_eq!(d.crop(screen.rect).unwrap(), *d.frames[0].pixels);
        assert_eq!(screen.snap(pos2(-6.3, -2.45)), pos2(-6.4, -2.4));
    }

    #[test]
    fn mixed_scale_stitches_and_leaves_holes_transparent() {
        let d = Desktop {
            frames: vec![
                frame(pos2(-8., 0.), 10, 5, 1.25, [11, 0, 0]),
                frame(pos2(0., 0.), 8, 8, 1., [22, 0, 0]),
            ],
        };
        let img = d.crop(d.extent()).unwrap();
        assert_eq!(img.dimensions(), (20, 10));
        assert_eq!(img.get_pixel(9, 4).0, [11, 0, 0, 255]);
        assert_eq!(img.get_pixel(10, 4).0, [22, 0, 0, 255]);
        assert_eq!(img.get_pixel(9, 5).0, [0; 4]);
        assert_eq!(img.get_pixel(19, 9).0, [22, 0, 0, 255]);
        assert!(
            d.crop(Rect::from_min_size(pos2(-7., 6.), Vec2::splat(1.)))
                .is_err()
        );
    }

    #[test]
    fn seam_belongs_to_next_monitor() {
        let left = frame(pos2(-8., 0.), 10, 5, 1.25, [11; 3]);
        let right = frame(pos2(0., 0.), 4, 4, 1., [22; 3]);
        let d = Desktop {
            frames: vec![left, right],
        };
        assert_eq!(
            d.frame_at(pos2(0., 2.)).unwrap().sample(pos2(0., 2.))[0],
            22
        );
        assert!(d.frame_at(pos2(4., 2.)).is_none());
    }
}
