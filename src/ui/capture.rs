use super::*;
use crate::i18n::tr;
use crate::{
    app::Finish,
    desktop::Frame,
    editor::{Drag, Edge, Editor, Origin},
    fonts::color_code,
    markup::{COLORS, Mark, Tool, arrow_head},
    picture::uv,
};
use egui::Shape;

const MASK: C = C::from_black_alpha(125);

fn darken(p: &Painter, bounds: Rect, inside: Option<Rect>) {
    let Some(r) = inside
        .map(|r| r.intersect(bounds))
        .filter(Rect::is_positive)
    else {
        p.rect_filled(bounds, 0, MASK);
        return;
    };
    for outside in [
        Rect::from_min_max(bounds.min, pos2(bounds.right(), r.top())),
        Rect::from_min_max(pos2(bounds.left(), r.bottom()), bounds.max),
        Rect::from_min_max(pos2(bounds.left(), r.top()), r.left_bottom()),
        Rect::from_min_max(r.right_top(), pos2(bounds.right(), r.bottom())),
    ] {
        if outside.is_positive() {
            p.rect_filled(outside, 0, MASK);
        }
    }
}

fn outline(p: &Painter, r: Rect, handles: bool) {
    p.rect_stroke(r, 0, (3.5, C::from_black_alpha(177)), StrokeKind::Middle);
    p.rect_stroke(r, 0, (1.5, WHITE), StrokeKind::Middle);
    if handles {
        for edge in Edge::ALL {
            if (r.width() < 34. && edge.0 == 0) || (r.height() < 34. && edge.1 == 0) {
                continue;
            }
            let anchor = edge.anchor(r);
            p.circle(anchor, 4.3, WHITE, (1.4, C::from_gray(32)));
        }
    }
}

impl View<'_> {
    pub(super) fn editor(&mut self, e: &Editor) {
        let p = self.p.clone();
        self.scene.exclusive = true;
        let selected = e.rect.filter(Rect::is_positive);
        let target = selected.or_else(|| {
            if e.drag.is_none() {
                e.candidate()
            } else {
                None
            }
        });
        for s in &self.app.screens {
            self.scene.input.push(s.rect);
            self.scene.visible.push(s.rect);
            if e.origin != Origin::Screen {
                p.rect_filled(s.rect, 0, C::from_black_alpha(190));
            }
        }
        for (f, tex) in e.desktop.frames.iter().zip(&e.textures) {
            let rect = f.screen.rect;
            if e.origin != Origin::Screen {
                shadow(&p, rect, 3, 34);
                p.rect_filled(rect, 0, C::from_gray(69));
            }
            p.image(tex.id(), rect, uv(), WHITE);
            darken(&p, rect, target);
        }

        let cursor_screen = nearest(&self.app.screens, e.cursor).rect;
        let mut cursor = CursorIcon::Crosshair;
        if let Some(r) = target {
            let clip = p.with_clip_rect(r);
            if let Some(preview) = &e.preview {
                if e.origin != Origin::Screen {
                    clip.rect_filled(r, 0, C::from_gray(69));
                }
                clip.image(preview.tex.id(), r, uv(), WHITE);
            } else {
                for mark in &e.marks {
                    self.paint_mark(&clip, mark)
                }
            }
            if let Some(draft) = &e.draft {
                if e.typing() {
                    let size = draft.style.font_size();
                    let placeholder = draft.text.is_empty() && e.preedit.is_empty();
                    let label = if placeholder {
                        tr::enter_text()
                    } else {
                        &draft.text
                    };
                    let bg = self.app.fonts.measure(label, size);
                    let rect = Rect::from_min_size(draft.start(), bg).expand(5.);
                    round_rect(
                        &clip,
                        rect,
                        4,
                        C::from_black_alpha(92),
                        C::from_white_alpha(175),
                    );
                    if let Some(layer) = &e.lettering {
                        clip.image(layer.tex.id(), layer.rect, uv(), WHITE);
                    } else if placeholder {
                        text(&clip, draft.start(), Align2::LEFT_TOP, label, size, WHITE);
                    } else {
                        self.paint_mark(&clip, draft);
                    }
                    let offset = self
                        .app
                        .fonts
                        .measure(draft.text.rsplit('\n').next().unwrap_or(""), size)
                        .x;
                    let y = (draft.text.split('\n').count() - 1) as f32 * size * 1.38;
                    let caret = draft.start() + vec2(offset + 1., y);
                    self.scene.ime_at =
                        Some(Rect::from_min_size(r.clamp(caret), vec2(1., size * 1.2)));
                    clip.line_segment([caret, caret + vec2(0., size * 1.2)], (2., WHITE));
                    if !e.preedit.is_empty() {
                        let glyphs = clip.layout_no_wrap(
                            e.preedit.clone(),
                            FontId::proportional(size),
                            WHITE,
                        );
                        let preedit_rect = Rect::from_min_size(caret, glyphs.size());
                        clip.rect_filled(preedit_rect.expand(2.), 3, C::from_gray(20));
                        clip.galley(caret, glyphs, WHITE);
                        clip.line_segment(
                            [preedit_rect.left_bottom(), preedit_rect.right_bottom()],
                            (1.5, WHITE),
                        );
                    }
                } else {
                    self.paint_mark(&clip, draft);
                }
            }
            if !e.unobstructed {
                outline(
                    &p,
                    r,
                    selected.is_some() && e.drag.is_none() && e.tool == Tool::Select,
                );
            }
            if selected.is_some() {
                cursor = match e.drag {
                    Some(Drag::Move(..)) => CursorIcon::Grabbing,
                    Some(Drag::Resize(edge, _)) => edge.cursor(),
                    _ if e.tool == Tool::Select => {
                        if let Some(edge) = Edge::at(r, e.cursor) {
                            edge.cursor()
                        } else if r.contains(e.cursor) {
                            CursorIcon::Grab
                        } else {
                            CursorIcon::Crosshair
                        }
                    }
                    _ if e.tool == Tool::Text => CursorIcon::Text,
                    _ => CursorIcon::Crosshair,
                };
            }
            if e.unobstructed {
                p.ctx().set_cursor_icon(cursor);
                return;
            }
            let [w, h] = e.desktop.size_for(r);
            let label = format!("{w} × {h} px");
            let size = vec2(22. + label.len() as f32 * 8., 26.);
            let scr = nearest(&self.app.screens, r.min).rect.shrink(6.);
            let badge = keep_inside(Rect::from_min_size(r.min + vec2(0., -35.), size), scr);
            p.rect_filled(badge, 7, C::from_black_alpha(212));
            mono(
                &p,
                badge.center(),
                Align2::CENTER_CENTER,
                label,
                12.5,
                WHITE,
            );
        }
        let magnify = self.app.settings.magnifier
            && (selected.is_none() || matches!(e.drag, Some(Drag::Create(..) | Drag::Resize(..))));
        let lens = if magnify && let Some(f) = e.desktop.frame_at(e.cursor) {
            cursor = CursorIcon::None;
            self.magnifier(e, f, cursor_screen)
        } else {
            Rect::NOTHING
        };
        p.ctx().set_cursor_icon(cursor);
        if let Some(r) = selected {
            if e.drag.is_none() {
                let screen = nearest(&self.app.screens, r.center()).rect;
                self.toolbar(e, r, screen);
            }
        } else if e.drag.is_none() {
            let note = if e.candidate().is_some() {
                tr::select_hint()
            } else {
                tr::select_full_hint()
            };
            let note = p.layout(
                local_hint(note).into_owned(),
                FontId::proportional(14.),
                self.t.text,
                (cursor_screen.width() - 80.).max(80.),
            );
            let size = note.size() + vec2(60., 24.);
            // A translated hint may wrap. Keep both the sampled pixel and
            // magnifier unobstructed even on a small logical display.
            let offset = vec2(0., (size.y / 2. + 8.).max(56.));
            let Some(pill) = [
                cursor_screen.center_bottom() - offset,
                cursor_screen.center_top() + offset,
            ]
            .into_iter()
            .map(|center| Rect::from_center_size(center, size))
            .find(|r| !r.expand(48.).contains(e.cursor) && !r.expand(8.).intersects(lens)) else {
                return;
            };
            shadow(&p, pill, 14, 18);
            round_rect(&p, pill, 14, self.t.bg, self.t.border);
            icon(
                &p,
                Icon::Scan,
                pill.left_center() + vec2(23., 0.),
                19.,
                self.t.icon,
            );
            p.galley(pill.min + vec2(42., 12.), note, self.t.text);
        }
    }

    fn magnifier(&self, e: &Editor, f: &Frame, screen: Rect) -> Rect {
        let p = &self.p;
        let point = f.screen.to_pixel(e.cursor);
        let (x, y) = (point.x.floor() as i32, point.y.floor() as i32);
        let size = vec2(160., 148.);
        let mut anchor = e.cursor + vec2(26., 26.);
        if anchor.x + size.x > screen.right() - 8. {
            anchor.x = e.cursor.x - size.x - 26.
        }
        if anchor.y + size.y > screen.bottom() - 8. {
            anchor.y = e.cursor.y - size.y - 26.
        }
        let lens = keep_inside(Rect::from_min_size(anchor, size), screen.shrink(6.));
        shadow(p, lens, 14, 22);
        round_rect(p, lens, 14, self.t.bg, self.t.border);
        let origin = lens.min + vec2(8.5, 8.);
        let cell = 11.;
        for cy in 0..9 {
            for cx in 0..13 {
                let px = x + cx - 6;
                let py = y + cy - 4;
                let square = at(origin, cx as f32 * cell, cy as f32 * cell, cell, cell);
                let c = f
                    .pixels
                    .get_pixel_checked(px as u32, py as u32)
                    .map(|v| rgb(v[0], v[1], v[2]))
                    .unwrap_or(self.t.hover);
                p.rect_filled(square, 0, c);
                p.rect_stroke(
                    square,
                    0,
                    (0.5, C::from_black_alpha(50)),
                    StrokeKind::Inside,
                );
            }
        }
        let pixel = at(origin, 6. * cell, 4. * cell, cell, cell);
        p.rect_stroke(pixel, 0, (3., C::BLACK), StrokeKind::Outside);
        p.rect_stroke(pixel, 0, (1.5, WHITE), StrokeKind::Outside);
        let [r, g, b, _] = f.sample(e.cursor);
        p.circle(
            lens.left_bottom() + vec2(19., -21.),
            6.,
            rgb(r, g, b),
            (1., alpha(self.t.text, 65)),
        );
        mono(
            p,
            lens.left_bottom() + vec2(32., -21.),
            Align2::LEFT_CENTER,
            color_code([r, g, b]),
            14.,
            self.t.text,
        );
        let key = at(lens.min, 124., 117., 24., 20.);
        keycap(p, key, "C", self.t, self.t.icon);
        for d in [vec2(0., 1.), vec2(1., 0.), vec2(-1., 0.), vec2(0., -1.)] {
            let bar = [e.cursor + d * 3., e.cursor + d * 16.];
            p.line_segment(bar, (3., C::BLACK));
            p.line_segment(bar, (1.5, WHITE));
        }
        let coord = format!("{x}, {y}");
        let badge = Rect::from_center_size(
            e.cursor + vec2(0., -33.),
            vec2(coord.len() as f32 * 7.5 + 16., 20.),
        );
        if screen.contains_rect(badge) {
            p.rect_filled(badge, 5, C::from_black_alpha(187));
            mono(p, badge.center(), Align2::CENTER_CENTER, coord, 11., WHITE);
        }
        lens
    }

    fn paint_mark(&self, p: &Painter, m: &Mark) {
        let a = m.start();
        let b = m.end();
        let r = Rect::from_two_pos(a, b);
        let [red, green, blue] = m.style.rgb;
        let c = rgb(red, green, blue);
        let w = m.style.width;
        let stroke = Stroke::new(w, c);
        match m.tool {
            Tool::Box => {
                p.rect_stroke(r, 0, stroke, StrokeKind::Middle);
            }
            Tool::Oval => {
                p.add(Shape::ellipse_stroke(r.center(), r.size() / 2., stroke));
            }
            Tool::Line | Tool::Arrow => {
                p.line_segment([a, b], stroke);
                if m.tool == Tool::Arrow {
                    p.line(arrow_head(a, b, w).to_vec(), stroke);
                }
            }
            Tool::Pen | Tool::Marker => {
                let s = if m.tool == Tool::Marker {
                    Stroke::new(w * 5., alpha(c, 96))
                } else {
                    stroke
                };
                if m.points.len() > 1 {
                    p.line(m.points.clone(), s);
                } else {
                    p.circle_filled(a, s.width / 2., s.color);
                }
            }
            Tool::Cover => {
                p.rect_filled(r, 0, c);
            }
            Tool::Mosaic | Tool::Blur => {
                p.rect_filled(r, 0, C::from_black_alpha(150));
                p.rect_stroke(r, 0, (1., WHITE), StrokeKind::Inside);
                if r.width() > 35. && r.height() > 35. {
                    icon(p, Icon::Tool(m.tool), r.center(), 20., WHITE)
                }
            }
            Tool::Text => {
                let size = m.style.font_size();
                text(p, a, Align2::LEFT_TOP, &m.text, size, c);
            }
            Tool::Number => {
                let r = m.style.badge_radius();
                p.circle_filled(a, r, c);
                text(p, a, Align2::CENTER_CENTER, &m.text, r * 1.2, WHITE);
            }
            _ => {}
        }
    }

    fn toolbar(&mut self, e: &Editor, rect: Rect, screen: Rect) {
        let p = self.p.clone();
        let t = self.t;
        let step = 34f32;
        let tool_count = Tool::ORDER.len();
        let narrow = screen.width() < 838.;
        let unit = step.min((screen.width() - 40.) / (tool_count as f32 + 1.));
        let tools_w = unit * (tool_count as f32 + 1.) + 8.;
        let actions_w = 316.;
        let size = if narrow {
            vec2(tools_w.max(actions_w) + 16., 92.)
        } else {
            vec2(tools_w + actions_w + 16., 50.)
        };
        let total = size.y + if e.palette { 51. } else { 0. };
        let mut top = rect.bottom() + 14.;
        let mut left = rect.right() - size.x;
        let safe = screen.shrink(10.);
        if top + total > safe.bottom() {
            if rect.top() - total - 14. >= safe.top() {
                top = rect.top() - total - 14.;
            } else {
                top = (rect.bottom() - total - 14.).min(safe.bottom() - total);
                left -= 14.;
            }
        }
        let base = keep_inside(
            Rect::from_min_size(pos2(left, top), vec2(size.x, total)),
            safe,
        )
        .min;
        let bar = Rect::from_min_size(base, size);
        self.panel(bar, 14);
        let tools_start = base + vec2(8., 8.);
        for (i, tool) in Tool::ORDER.into_iter().enumerate() {
            let r = at(tools_start, i as f32 * unit, 0., unit, 34.);
            self.button(
                r,
                Icon::Tool(tool),
                Action::Tool(tool),
                tool.label(),
                e.tool == tool,
            );
        }
        let swatch = at(tools_start, tool_count as f32 * unit + 4., 0., unit, 34.);
        let over = self.zone(swatch, Action::Palette);
        if over || e.palette {
            p.rect_filled(swatch, 8, t.hover);
        }
        if over {
            self.tip = Some((swatch, tr::palette().into()))
        }
        let [red, green, blue] = e.style.rgb;
        p.circle(swatch.center(), 9., rgb(red, green, blue), (1.5, t.text));
        let a = if narrow {
            bar.right_bottom() - vec2(actions_w + 8., 42.)
        } else {
            tools_start + vec2(tools_w, 0.)
        };
        if !narrow {
            p.line_segment([a + vec2(1., 7.), a + vec2(1., 27.)], (1., t.border));
        }
        for (x, ic, action, hint) in [
            (
                7.,
                Icon::Undo,
                if e.can_undo() {
                    Action::Undo
                } else {
                    Action::Block
                },
                tr::undo(),
            ),
            (
                41.,
                Icon::Redo,
                if e.can_redo() {
                    Action::Redo
                } else {
                    Action::Block
                },
                tr::redo(),
            ),
            (79., Icon::Close, Action::Dismiss, tr::cancel()),
            (
                113.,
                Icon::Save,
                Action::Done(Finish::Save),
                tr::save_png_key(),
            ),
        ] {
            self.button(at(a, x, 0., 34., 34.), ic, action, hint, false);
        }
        let editing = matches!(e.origin, Origin::Pin(_));
        for (x, kind, ic, label, hint, primary) in [
            (
                153.,
                Finish::Pin,
                if editing { Icon::Check } else { Icon::Pin },
                if editing { tr::apply() } else { tr::pin() },
                if editing {
                    tr::apply_key()
                } else {
                    tr::pin_key()
                },
                editing,
            ),
            (
                237.,
                Finish::Copy,
                Icon::Copy,
                tr::copy(),
                tr::copy_key(),
                !editing,
            ),
        ] {
            let r = at(a, x, 0., 78., 34.);
            let over = self.zone(r, Action::Done(kind));
            let (bg, ink) = if primary {
                t.action(over)
            } else {
                (if over { t.hover } else { t.sub }, t.text)
            };
            p.rect_filled(r, 9, bg);
            icon(&p, ic, r.left_center() + vec2(19., 0.), 17., ink);
            bold(
                &p,
                r.left_center() + vec2(34., 0.),
                Align2::LEFT_CENTER,
                label,
                14.,
                ink,
            );
            if over {
                self.tip = Some((r, local_hint(hint).into_owned()))
            }
        }
        if e.palette {
            let width = 408f32.min(safe.width());
            let palette = keep_inside(
                Rect::from_min_size(
                    bar.center_bottom() + vec2(-width / 2., 7.),
                    vec2(width, 44.),
                ),
                safe,
            );
            self.panel(palette, 12);
            let inc = (width - 24.) / 12.;
            for (i, [r, g, b]) in COLORS.into_iter().enumerate() {
                let square = at(palette.min, 7. + i as f32 * inc, 6., inc, 32.);
                let over = self.zone(square, Action::Color(i));
                if e.style.rgb == [r, g, b] || over {
                    p.circle_stroke(square.center(), 12., (1.5, t.text));
                }
                p.circle(square.center(), 9., rgb(r, g, b), (1., alpha(t.text, 58)));
            }
            p.line_segment(
                [
                    palette.min + vec2(11. + 8. * inc, 10.),
                    palette.min + vec2(11. + 8. * inc, 34.),
                ],
                (1., t.border),
            );
            for (i, w) in [2, 4, 7, 11].into_iter().enumerate() {
                let square = at(palette.min, 15. + (i + 8) as f32 * inc, 6., inc, 32.);
                let over = self.zone(square, Action::Width(w));
                if e.style.width.round() == w as f32 || over {
                    p.rect_filled(square, 8, t.selected);
                }
                p.circle_filled(square.center(), w as f32 * 0.6 + 0.65, t.text);
                if over {
                    self.tip = Some((square, tr::width_hint(w)))
                }
            }
        }
    }
}
