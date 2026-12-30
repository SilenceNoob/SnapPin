use crate::{
    desktop::{Screen, keep_inside, nearest},
    picture::{display_size, fit, texture},
    storage::Pixels,
};
use egui::{Context, Pos2, Rect, TextureHandle, TextureOptions, Vec2};
use image::imageops;
use std::{collections::VecDeque, sync::Arc};

pub type Id = u64;

pub struct Pin {
    pub id: Id,
    pub image: Pixels,
    pub tex: TextureHandle,
    pub rect: Rect,
    pub opacity: f32,
    pub passthrough: bool,
    pub hidden: bool,
    pub thumbnail: Option<Vec2>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transform {
    Clockwise,
    CounterClockwise,
    FlipX,
    FlipY,
}

impl Pin {
    pub fn new(id: Id, ctx: &Context, image: Pixels, rect: Rect) -> Self {
        let tex = texture(ctx, &image, TextureOptions::LINEAR);
        Self {
            id,
            image,
            tex,
            rect,
            opacity: 1.,
            passthrough: false,
            hidden: false,
            thumbnail: None,
        }
    }

    pub fn zoom(&mut self, p: Pos2, factor: f32) {
        let old = self.rect.size();
        let longest = old.max_elem();
        let next = (longest * factor).clamp(32., 32768.);
        let ratio = next / longest;
        self.rect = Rect::from_min_size(p - (p - self.rect.min) * ratio, old * ratio);
        self.thumbnail = None;
    }

    pub fn scale(&self, screen: Screen) -> f32 {
        self.rect.width() * screen.scale().x / self.image.width() as f32
    }

    pub fn resize(&mut self, size: Vec2) {
        self.rect = Rect::from_center_size(self.rect.center(), size);
        self.thumbnail = None;
    }

    pub fn toggle_thumbnail(&mut self) {
        let center = self.rect.center();
        let size = self.thumbnail.take().unwrap_or_else(|| {
            let size = self.rect.size();
            self.thumbnail = Some(size);
            fit(size, Vec2::splat((size.max_elem() * 0.45).clamp(40., 160.)))
        });
        self.rect = Rect::from_center_size(center, size);
    }

    pub fn transform(&mut self, ctx: &Context, op: Transform) {
        let img = &*self.image;
        let pixels = match op {
            Transform::Clockwise => imageops::rotate90(img),
            Transform::CounterClockwise => imageops::rotate270(img),
            Transform::FlipX => imageops::flip_horizontal(img),
            Transform::FlipY => imageops::flip_vertical(img),
        };
        let rotate = matches!(op, Transform::Clockwise | Transform::CounterClockwise);
        if rotate {
            self.resize(egui::vec2(self.rect.height(), self.rect.width()));
        }
        self.replace(ctx, Arc::new(pixels));
    }

    pub fn replace(&mut self, ctx: &Context, image: Pixels) {
        self.tex = texture(ctx, &image, TextureOptions::LINEAR);
        self.image = image;
    }

    pub fn rescue(&mut self, screens: &[Screen], force: bool) {
        if force {
            self.hidden = false;
            self.passthrough = false;
        }
        if screens.is_empty() {
            return;
        }
        let visible = screens.iter().any(|s| {
            let overlap = self.rect.intersect(s.rect);
            overlap.is_positive()
                && overlap.size().min_elem() >= 24f32.min(self.rect.size().min_elem())
        });
        if !visible || force {
            let screen = nearest(screens, self.rect.center()).rect.shrink(12.);
            if screen.width() < self.rect.width() || screen.height() < self.rect.height() {
                self.resize(fit(self.rect.size(), screen.size()));
            }
            self.rect = keep_inside(self.rect, screen);
        }
    }

    pub fn at_center(image: &Pixels, screen: Screen, offset: Vec2) -> Rect {
        let base = display_size(image) / screen.scale().x;
        let max = screen.rect.size() * 0.72;
        let mut size = base * ((max / base).min_elem().min(1.));
        if size.max_elem() < 88. {
            size = fit(size, Vec2::splat(88.))
        }
        keep_inside(
            Rect::from_center_size(screen.rect.center() + offset, size),
            screen.rect,
        )
    }
}

pub struct Recent {
    pub id: Id,
    pub when: String,
    pub image: Pixels,
    pub thumb: TextureHandle,
}

#[derive(Default)]
pub struct History {
    pub entries: VecDeque<Recent>,
    bytes: usize,
}

impl History {
    const LIMIT: usize = 192 * 1024 * 1024;
    const COUNT: usize = 16;

    pub fn add(&mut self, ctx: &Context, id: Id, image: Pixels) {
        // A pin and the corresponding history entry share the same original.
        if let Some(matching) = self.entries.iter().find(|x| Arc::ptr_eq(&x.image, &image)) {
            self.remove(matching.id);
        }
        let bytes = image.as_raw().len();
        if bytes > Self::LIMIT {
            return;
        }
        while self.bytes + bytes > Self::LIMIT || self.entries.len() >= Self::COUNT {
            if let Some(last) = self.entries.pop_back() {
                self.bytes -= last.image.as_raw().len()
            }
        }
        let thumb = if image.width() > 256 || image.height() > 160 {
            imageops::thumbnail(
                image.as_ref(),
                fit(display_size(&image), egui::vec2(256., 160.))
                    .x
                    .round()
                    .max(1.) as u32,
                fit(display_size(&image), egui::vec2(256., 160.))
                    .y
                    .round()
                    .max(1.) as u32,
            )
        } else {
            image.as_ref().clone()
        };
        let thumb = texture(ctx, &Arc::new(thumb), TextureOptions::LINEAR);
        self.entries.push_front(Recent {
            id,
            when: chrono::Local::now().format("%H:%M").to_string(),
            image,
            thumb,
        });
        self.bytes += bytes;
    }

    pub fn remove(&mut self, id: Id) {
        if let Some(idx) = self.entries.iter().position(|e| e.id == id)
            && let Some(entry) = self.entries.remove(idx)
        {
            self.bytes -= entry.image.as_raw().len()
        }
    }

    pub fn get(&self, id: Id) -> Option<Pixels> {
        self.entries
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.image.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::frame;
    use egui::{pos2, vec2};
    #[test]
    fn history_evicts_oldest_and_deduplicates_shared_originals() {
        let ctx = Context::default();
        let mut history = History::default();
        for id in 1..=19 {
            let image = frame(Pos2::ZERO, 10, 20, 1., [id as u8; 3]).pixels;
            history.add(&ctx, id, image);
        }
        assert!(history.get(3).is_none());
        assert_eq!(history.entries.len(), History::COUNT);
        history.add(&ctx, 20, history.get(9).unwrap());
        assert!(history.get(9).is_none());
        assert_eq!(history.entries.front().unwrap().id, 20);
        assert_eq!(history.bytes, History::COUNT * 800);
        history.remove(20);
        assert_eq!(history.bytes, (History::COUNT - 1) * 800);
    }
    #[test]
    fn anchor_zoom_rotation_and_rescue() {
        let ctx = Context::default();
        let f = frame(Pos2::ZERO, 120, 64, 1., [5, 6, 7]);
        let s = Screen {
            rect: Rect::from_min_size(Pos2::ZERO, vec2(600., 480.)),
            ..f.screen
        };
        let mut p = Pin::new(1, &ctx, f.pixels, f.screen.rect);
        let at = pos2(30., 16.);
        p.zoom(at, 2.);
        assert_eq!((at - p.rect.min) / p.rect.size(), Vec2::splat(0.25));
        p.toggle_thumbnail();
        p.toggle_thumbnail();
        assert_eq!(p.rect.size(), vec2(240., 128.));
        p.transform(&ctx, Transform::Clockwise);
        assert_eq!(p.image.dimensions(), (64, 120));
        assert_eq!(p.rect.size(), vec2(128., 240.));
        p.rect = p.rect.translate(vec2(-1000., 900.));
        p.passthrough = true;
        p.hidden = true;
        p.rescue(&[s], true);
        assert!(s.rect.contains_rect(p.rect));
        assert!(!p.passthrough && !p.hidden);
    }
}
