use crate::i18n::tr;
use std::sync::Arc;

use anyhow::{Context as _, Result};
use egui::{Context, Pos2, Rect, TextureHandle, TextureOptions, Vec2, vec2};

use crate::{
    desktop::{Desktop, Frame, Screen, keep_inside},
    fonts::Fonts,
    markup::{self, Mark, Style, Tool},
    picture::{display_size, texture},
    pins::Id,
    storage::Pixels,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Screen,
    Pin(Id),
    History,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge(pub i8, pub i8);

impl Edge {
    pub const ALL: [Self; 8] = [
        Self(-1, -1),
        Self(0, -1),
        Self(1, -1),
        Self(1, 0),
        Self(1, 1),
        Self(0, 1),
        Self(-1, 1),
        Self(-1, 0),
    ];
    pub fn anchor(self, r: Rect) -> Pos2 {
        r.center() + vec2(self.0 as f32, self.1 as f32) * r.size() * 0.5
    }

    pub fn at(r: Rect, p: Pos2) -> Option<Self> {
        if !r.expand(7.).contains(p) {
            return None;
        }
        let edge = |v: f32, a: f32, b: f32| {
            let da = (a - v).abs();
            let db = (b - v).abs();
            if da.min(db) > 6. {
                0
            } else if da < db {
                -1
            } else {
                1
            }
        };
        let result = Self(
            edge(p.x, r.left(), r.right()),
            edge(p.y, r.top(), r.bottom()),
        );
        (result != Self(0, 0)).then_some(result)
    }

    pub fn resize(self, r: Rect, p: Pos2) -> Rect {
        let mut a = r.min;
        let mut b = r.max;
        if self.0 < 0 {
            a.x = p.x
        } else if self.0 > 0 {
            b.x = p.x
        }
        if self.1 < 0 {
            a.y = p.y
        } else if self.1 > 0 {
            b.y = p.y
        }
        Rect::from_two_pos(a, b)
    }

    pub fn cursor(self) -> egui::CursorIcon {
        use egui::CursorIcon::*;
        if self.0 == 0 {
            ResizeVertical
        } else if self.1 == 0 {
            ResizeHorizontal
        } else if self.0 == self.1 {
            ResizeNwSe
        } else {
            ResizeNeSw
        }
    }
}

#[derive(Clone, Copy)]
pub enum Drag {
    Create(Pos2),
    Move(Pos2, Rect),
    Resize(Edge, Rect),
    Paint,
}

#[derive(Clone)]
enum Change {
    Insert(usize, Mark),
    Remove(usize),
}

pub struct Preview {
    pub image: Pixels,
    pub tex: TextureHandle,
}

pub struct Lettering {
    draft: Mark,
    view: Rect,
    pub rect: Rect,
    pub tex: TextureHandle,
}

pub struct Editor {
    pub origin: Origin,
    pub desktop: Desktop,
    pub textures: Vec<TextureHandle>,
    pub candidates: Vec<Rect>,
    pub rect: Option<Rect>,
    pub drag: Option<Drag>,
    pub tool: Tool,
    pub style: Style,
    pub cursor: Pos2,
    pub marks: Vec<Mark>,
    undo: Vec<Change>,
    redo: Vec<Change>,
    pub draft: Option<Mark>,
    pub lettering: Option<Lettering>,
    pub preedit: String,
    pub preview: Option<Preview>,
    pub palette: bool,
    pub unobstructed: bool,
}

impl Editor {
    pub fn snip(
        ctx: &Context,
        desktop: Desktop,
        candidates: Vec<Rect>,
        cursor: Pos2,
        style: Style,
    ) -> Self {
        let textures = desktop
            .frames
            .iter()
            .map(|f| texture(ctx, &f.pixels, TextureOptions::NEAREST))
            .collect();
        Self {
            origin: Origin::Screen,
            desktop,
            textures,
            candidates,
            cursor,
            style,
            rect: None,
            drag: None,
            tool: Tool::Select,
            marks: vec![],
            undo: vec![],
            redo: vec![],
            draft: None,
            lettering: None,
            preedit: String::new(),
            preview: None,
            palette: false,
            unobstructed: false,
        }
    }

    pub fn from_picture(
        ctx: &Context,
        image: Pixels,
        origin: Origin,
        target: Screen,
        style: Style,
    ) -> Self {
        let size = display_size(&image) / target.scale().x;
        let room = (target.rect.size() - vec2(80., 236.)).max(Vec2::splat(60.));
        let ratio = (room / size)
            .min_elem()
            .min((500. / size.max_elem()).clamp(1., 8.));
        let r = Rect::from_center_size(target.rect.center() - vec2(0., 24.), size * ratio);
        let screen = Screen {
            rect: r,
            pixels: [image.width(), image.height()],
            id: target.id,
        };
        let desktop = Desktop {
            frames: vec![Frame {
                screen,
                pixels: image,
            }],
        };
        let mut e = Self::snip(ctx, desktop, vec![], r.center(), style);
        e.origin = origin;
        e.rect = Some(r);
        e.tool = Tool::Arrow;
        e
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn typing(&self) -> bool {
        self.draft.as_ref().is_some_and(|d| d.tool == Tool::Text)
    }

    pub fn snap(&self, p: Pos2) -> Pos2 {
        self.desktop
            .frame_at(p)
            .map(|f| f.screen.snap(p))
            .unwrap_or_else(|| self.desktop.extent().clamp(p))
    }

    pub fn candidate(&self) -> Option<Rect> {
        self.candidates
            .iter()
            .find(|r| r.contains(self.cursor))
            .copied()
    }

    pub fn activate(&mut self, tool: Tool) {
        self.finish_draft();
        self.drag = None;
        self.tool = tool;
        self.palette = false;
    }

    pub fn select_all(&mut self, all_outputs: bool) {
        self.finish_draft();
        let r = if all_outputs {
            self.desktop.extent()
        } else {
            self.desktop
                .frame_at(self.cursor)
                .map(|f| f.screen.rect)
                .unwrap_or(self.desktop.frames[0].screen.rect)
        };
        self.rect = Some(r);
        self.preview = None;
        self.drag = None;
    }

    pub fn begin(&mut self, p: Pos2, fonts: &Fonts) {
        self.cursor = p;
        self.palette = false;
        if self.typing() {
            self.finish_draft();
            return;
        }
        let at = self.snap(p);
        if let Some(r) = self.rect {
            if self.tool == Tool::Select
                && let Some(edge) = Edge::at(r, p)
            {
                self.drag = Some(Drag::Resize(edge, r));
                return;
            }
            if r.contains(p) {
                match self.tool {
                    Tool::Select => self.drag = Some(Drag::Move(at, r)),
                    Tool::Erase => {
                        if let Some(i) = self.marks.iter().rposition(|m| m.hit(p, fonts)) {
                            self.push(Change::Remove(i));
                        }
                    }
                    Tool::Number => {
                        let mut mark = Mark::new(Tool::Number, self.style, p);
                        let last = self
                            .marks
                            .iter()
                            .filter(|m| m.tool == Tool::Number)
                            .filter_map(|m| m.text.parse::<usize>().ok())
                            .max()
                            .unwrap_or(0);
                        mark.text = (last + 1).to_string();
                        self.push(Change::Insert(self.marks.len(), mark));
                    }
                    t => {
                        self.draft = Some(Mark::new(t, self.style, p));
                        if t != Tool::Text {
                            self.drag = Some(Drag::Paint)
                        }
                    }
                }
                return;
            }
        }
        if self.origin == Origin::Screen && self.marks.is_empty() {
            self.activate(Tool::Select);
            self.rect = None;
            self.preview = None;
            self.drag = Some(Drag::Create(at));
        }
    }

    pub fn motion(&mut self, p: Pos2, shift: bool) {
        self.cursor = p;
        let Some(drag) = self.drag else { return };
        let at = self.snap(p);
        let rect = match drag {
            Drag::Create(anchor) => {
                let mut last = at;
                if shift {
                    let d = at - anchor;
                    let side = d.x.abs().min(d.y.abs());
                    last = anchor + vec2(d.x.signum(), d.y.signum()) * side;
                }
                Rect::from_two_pos(anchor, last)
            }
            Drag::Move(start, r) => keep_inside(r.translate(at - start), self.desktop.extent()),
            Drag::Resize(edge, r) => edge.resize(r, at),
            Drag::Paint => {
                if let (Some(d), Some(r)) = (&mut self.draft, self.rect) {
                    d.extend(r.clamp(p), shift)
                }
                return;
            }
        };
        if rect != self.rect.unwrap_or(Rect::NOTHING) {
            self.preview = None;
        }
        self.rect = Some(rect);
    }

    pub fn release(&mut self, p: Pos2, shift: bool) {
        let Some(drag) = self.drag else { return };
        self.motion(p, shift);
        self.drag = None;
        if matches!(drag, Drag::Paint) {
            self.finish_draft();
            return;
        }
        let valid = self.rect.is_some_and(|r| {
            let [w, h] = self.desktop.size_for(r);
            r.is_positive() && w > 0 && h > 0
        });
        if !valid {
            self.rect = match drag {
                Drag::Resize(_, initial) | Drag::Move(_, initial) => Some(initial),
                _ => self
                    .candidate()
                    .or_else(|| self.desktop.frame_at(p).map(|f| f.screen.rect)),
            };
        }
    }

    pub fn nudge(&mut self, delta: Vec2, extend: bool) {
        let scale = self
            .desktop
            .frame_at(self.cursor)
            .or_else(|| self.rect.and_then(|r| self.desktop.frame_at(r.center())))
            .map_or(Vec2::splat(1.), |f| f.screen.scale());
        let step = delta / scale;
        let extent = self.desktop.extent();
        if let Some(r) = self.rect {
            let new = if extend {
                Rect::from_min_max(r.min, extent.clamp(r.max + step))
            } else {
                keep_inside(r.translate(step), extent)
            };
            if new.is_positive() && self.desktop.size_for(new).iter().all(|&s| s > 0) {
                self.rect = Some(new);
                self.preview = None;
            }
        } else {
            self.cursor = extent.shrink(0.001).clamp(self.cursor + step);
        }
    }

    pub fn append_text(&mut self, text: &str) {
        if let Some(d) = self.draft.as_mut().filter(|m| m.tool == Tool::Text) {
            let left = 2048usize.saturating_sub(d.text.chars().count());
            d.text.extend(
                text.chars()
                    .filter(|&c| !c.is_control() || c == '\n')
                    .take(left),
            );
        }
    }

    pub fn finish_draft(&mut self) {
        self.preedit.clear();
        if let Some(d) = self.draft.take() {
            let valid = match d.tool {
                Tool::Text => !d.text.trim().is_empty(),
                Tool::Pen | Tool::Marker => true,
                _ => d.start().distance(d.end()) > 0.5,
            };
            if valid {
                self.push(Change::Insert(self.marks.len(), d))
            }
        }
    }

    pub fn back(&mut self) -> bool {
        if self.draft.take().is_some() {
            self.preedit.clear();
            self.drag = None;
        } else if self.palette {
            self.palette = false;
        } else if self.tool != Tool::Select {
            self.tool = Tool::Select;
        } else if self.rect.is_some() && self.origin == Origin::Screen {
            self.drag = None;
            self.rect = None;
            self.clear();
        } else {
            return false;
        }
        true
    }

    fn clear(&mut self) {
        self.preview = None;
        self.marks.clear();
        self.undo.clear();
        self.redo.clear();
    }

    fn apply(&mut self, change: Change) -> Change {
        self.preview = None;
        match change {
            Change::Insert(i, m) => {
                self.marks.insert(i, m);
                Change::Remove(i)
            }
            Change::Remove(i) => Change::Insert(i, self.marks.remove(i)),
        }
    }

    fn push(&mut self, change: Change) {
        let inverse = self.apply(change);
        self.undo.push(inverse);
        self.redo.clear();
    }

    pub fn undo(&mut self) {
        self.finish_draft();
        if let Some(change) = self.undo.pop() {
            let inverse = self.apply(change);
            self.redo.push(inverse);
        }
    }

    pub fn redo(&mut self) {
        if let Some(change) = self.redo.pop() {
            let inverse = self.apply(change);
            self.undo.push(inverse);
        }
    }

    pub fn export(&self, fonts: &Fonts) -> Result<Pixels> {
        if let Some(preview) = &self.preview {
            return Ok(preview.image.clone());
        }
        let r = self.rect.context(tr::select_first())?;
        let raw = self.desktop.crop(r)?;
        Ok(Arc::new(markup::render(raw, r, &self.marks, fonts)))
    }

    pub fn prepare_preview(&mut self, ctx: &Context, fonts: &Fonts) {
        self.prepare_lettering(ctx, fonts);
        if self.preview.is_some() || self.marks.is_empty() || self.drag.is_some() {
            return;
        }
        if let Ok(image) = self.export(fonts) {
            let tex = texture(ctx, &image, TextureOptions::NEAREST);
            self.preview = Some(Preview { image, tex });
        }
    }

    /// Use the PNG glyph renderer while typing too. Only redraw the area
    /// occupied by the draft, aligned to pixel edges in the exported image.
    fn prepare_lettering(&mut self, ctx: &Context, fonts: &Fonts) {
        let Some(draft) = self
            .draft
            .as_ref()
            .filter(|m| m.tool == Tool::Text && !m.text.is_empty())
        else {
            self.lettering = None;
            return;
        };
        let Some(view) = self.rect.filter(Rect::is_positive) else {
            return;
        };
        if self
            .lettering
            .as_ref()
            .is_some_and(|p| p.view == view && &p.draft == draft)
        {
            return;
        }
        self.lettering = None;
        let [w, h] = self.desktop.size_for(view);
        let scale = vec2(w as f32, h as f32) / view.size();
        let area = draft
            .bounds(fonts)
            .expand(draft.style.font_size() * 0.35)
            .intersect(view);
        if !area.is_positive() {
            return;
        }
        let min = ((area.min - view.min) * scale).floor();
        let max = ((area.max - view.min) * scale).ceil();
        let size = max - min;
        if size.min_elem() < 1. || size.x * size.y > 8_388_608. || size.max_elem() > 32768. {
            return;
        }
        let rect = Rect::from_min_max(view.min + min / scale, view.min + max / scale);
        let transparent = image::RgbaImage::new(size.x as u32, size.y as u32);
        let image = markup::render(transparent, rect, std::slice::from_ref(draft), fonts);
        self.lettering = Some(Lettering {
            draft: draft.clone(),
            view,
            rect,
            tex: texture(ctx, &Arc::new(image), TextureOptions::NEAREST),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::frame;
    use egui::pos2;
    #[test]
    fn reverse_drag_nudge_erase_undo_and_branch() {
        let ctx = Context::default();
        let fonts = Fonts::load(&ctx);
        let desktop = Desktop {
            frames: vec![frame(Pos2::ZERO, 250, 125, 1.25, [120; 3])],
        };
        let mut e = Editor::snip(&ctx, desktop, vec![], Pos2::ZERO, Style::default());
        e.begin(pos2(168., 88.), &fonts);
        e.release(pos2(8., 8.), false);
        assert_eq!(e.desktop.size_for(e.rect.unwrap()), [200, 100]);
        e.nudge(vec2(1., 0.), true);
        assert_eq!(e.desktop.size_for(e.rect.unwrap()), [201, 100]);
        e.activate(Tool::Cover);
        e.begin(pos2(20., 20.), &fonts);
        e.release(pos2(40., 40.), false);
        e.prepare_preview(&ctx, &fonts);
        let before = e.export(&fonts).unwrap();
        assert_eq!(before.get_pixel(20, 20).0, [255, 74, 91, 255]);
        e.activate(Tool::Erase);
        e.begin(pos2(25., 25.), &fonts);
        assert!(e.marks.is_empty());
        e.undo();
        assert_eq!(before, e.export(&fonts).unwrap());
        e.redo();
        e.undo();
        e.activate(Tool::Text);
        e.begin(pos2(42., 38.), &fonts);
        e.append_text("hello");
        e.finish_draft();
        assert!(!e.can_redo());
        assert_ne!(before, e.export(&fonts).unwrap());
    }
}
