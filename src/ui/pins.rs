use super::*;
use crate::i18n::tr;
use crate::{
    app::PinAction,
    picture::uv,
    pins::{Pin, Transform},
};

impl View<'_> {
    pub(super) fn pins(&mut self) {
        let app = self.app;
        let p = self.p.clone();
        for pin in &app.pins {
            if !app.is_visible(pin) {
                continue;
            }
            let r = pin.rect;
            let focused = app.hover == Some(pin.id) && !pin.passthrough && app.panel.is_none();
            self.scene.visible.push(r.expand(25.));
            if !pin.passthrough {
                self.scene.input.push(r)
            }
            let tint = C::from_white_alpha((pin.opacity * 255.).round() as u8);
            p.add(
                Shadow {
                    offset: [0, 5],
                    blur: 17,
                    spread: 0,
                    color: C::from_black_alpha((78. * pin.opacity) as u8),
                }
                .as_shape(r, 1),
            );
            if focused {
                // A second dark edge keeps the white focus line visible on white windows.
                p.rect_stroke(r, 0, (2.5, C::from_black_alpha(156)), StrokeKind::Outside);
            }
            p.rect_stroke(
                r,
                0,
                if focused {
                    (1.5, WHITE)
                } else {
                    (1., C::from_black_alpha((55. * pin.opacity) as u8))
                },
                StrokeKind::Outside,
            );
            p.image(pin.tex.id(), r, uv(), tint);
        }
        if app.panel.is_some() {
            return;
        }
        if let Some((id, at)) = app.menu {
            if let Some(pin) = app.pin(id) {
                self.menu(pin, at)
            }
        } else if let Some(pin) = app.hover.and_then(|id| app.pin(id))
            && app.is_visible(pin)
            && !pin.passthrough
        {
            p.ctx().set_cursor_icon(if app.moving.is_some() {
                CursorIcon::Grabbing
            } else {
                CursorIcon::Grab
            });
            self.pin_bar(pin);
        }
    }

    fn pin_bar(&mut self, pin: &Pin) {
        let t = self.t;
        let r = pin.rect;
        let at = self
            .app
            .pointer
            .filter(|&p| r.contains(p))
            .unwrap_or(r.center());
        let screen = nearest(&self.app.screens, at);
        let safe = screen.rect.shrink(8.);
        let show_detail = self.app.moving.is_none();
        let w = if show_detail { 319. } else { 120. };
        let y = if r.top() - 51. > safe.top() {
            r.top() - 49.
        } else if r.bottom() + 51. < safe.bottom() {
            r.bottom() + 7.
        } else {
            r.top().max(safe.top()) + 8.
        };
        let bar = keep_inside(
            Rect::from_min_size(pos2(r.right() - w, y), vec2(w, 41.)),
            safe,
        );
        let status = format!(
            "{:.0}%  ·  {:.0}%",
            pin.scale(screen) * 100.,
            pin.opacity * 100.
        );
        if show_detail {
            // Keep the toolbar reachable while crossing the small shadow gap.
            let bridge = bar.expand2(vec2(0., 10.)).intersect(r.expand(10.));
            if bridge.is_positive() {
                self.scene.input.push(bridge);
                self.zone(bridge, Action::Block);
            }
        }
        // A toolbar above/below the pin must not cast its shadow onto
        // the pixels the user is comparing.
        let full = self.p.clip_rect();
        let mut clip = full;
        if bar.bottom() < r.top() {
            clip.max.y = clip.max.y.min(r.top());
        } else if bar.top() > r.bottom() {
            clip.min.y = clip.min.y.max(r.bottom());
        }
        self.p.set_clip_rect(clip);
        self.panel(bar, 12);
        self.p.set_clip_rect(full);
        mono(
            &self.p,
            bar.left_center() + vec2(59., 0.),
            Align2::CENTER_CENTER,
            status,
            12.,
            t.text,
        );
        if !show_detail {
            return;
        }
        let separator = bar.left_center() + vec2(116., 0.);
        self.p.line_segment(
            [separator - vec2(0., 10.), separator + vec2(0., 10.)],
            (1., t.divider),
        );
        for (i, (ic, op, hint)) in [
            (Icon::Edit, PinAction::Edit, tr::edit_key()),
            (Icon::Copy, PinAction::Copy, tr::copy_key()),
            (Icon::Save, PinAction::Save, tr::save_key()),
            (Icon::More, PinAction::Menu, tr::menu_key()),
            (Icon::Hidden, PinAction::Hide, tr::hide_key()),
            (Icon::Close, PinAction::Remove, tr::remove_key()),
        ]
        .into_iter()
        .enumerate()
        {
            let square = at_rect(bar.min, 121. + i as f32 * 32., 4.5);
            self.button(square, ic, Action::Pin(pin.id, op), hint, false);
        }
    }

    fn menu(&mut self, pin: &Pin, position: Pos2) {
        let t = self.t;
        let p = self.p.clone();
        let screen = nearest(&self.app.screens, position);
        let safe = screen.rect.shrink(10.);
        self.scene.input.push(screen.rect);
        self.scene.exclusive = true;
        let menu = keep_inside(Rect::from_min_size(position, vec2(258., 424.)), safe);
        self.panel(menu, 16);
        let a = menu.min;
        text(
            &p,
            a + vec2(17., 23.),
            Align2::LEFT_CENTER,
            format!("{} × {} px", pin.image.width(), pin.image.height()),
            14.,
            t.text,
        );
        mono(
            &p,
            a + vec2(238., 23.),
            Align2::RIGHT_CENTER,
            format!("{:.0}%", pin.scale(screen) * 100.),
            13.,
            t.text,
        );
        for (i, (kind, op, hint)) in [
            (
                Icon::RotateLeft,
                Transform::CounterClockwise,
                tr::rotate_left(),
            ),
            (Icon::RotateRight, Transform::Clockwise, tr::rotate_right()),
            (Icon::FlipH, Transform::FlipX, tr::flip_horizontal()),
            (Icon::FlipV, Transform::FlipY, tr::flip_vertical()),
        ]
        .into_iter()
        .enumerate()
        {
            let rect = at(a, 12. + i as f32 * 59., 46., 55., 35.);
            p.rect_filled(rect, 9, t.sub);
            self.button(
                rect,
                kind,
                Action::Pin(pin.id, PinAction::Transform(op)),
                hint,
                false,
            );
        }
        text(
            &p,
            a + vec2(17., 107.),
            Align2::LEFT_CENTER,
            tr::pin_opacity(),
            14.,
            t.text,
        );
        mono(
            &p,
            a + vec2(178., 107.),
            Align2::CENTER_CENTER,
            format!("{:.0}%", pin.opacity * 100.),
            13.,
            t.muted,
        );
        self.button(
            at(a, 110., 91., 31., 31.),
            Icon::Minus,
            Action::Pin(pin.id, PinAction::Opacity(-1)),
            tr::decrease(),
            false,
        );
        self.button(
            at(a, 211., 91., 31., 31.),
            Icon::Plus,
            Action::Pin(pin.id, PinAction::Opacity(1)),
            tr::increase(),
            false,
        );
        p.line_segment([a + vec2(16., 132.), a + vec2(242., 132.)], (1., t.divider));
        for (i, (kind, op, label, shortcut)) in [
            (Icon::Edit, PinAction::Edit, tr::annotate(), "Space"),
            (Icon::Copy, PinAction::Copy, tr::copy(), "Ctrl + C"),
            (Icon::Save, PinAction::Save, tr::save_png(), "Ctrl + S"),
            (Icon::Size, PinAction::Reset, tr::reset_size(), "0"),
            (
                Icon::Photo,
                PinAction::Thumb,
                if pin.thumbnail.is_some() {
                    tr::expand()
                } else {
                    tr::thumbnail()
                },
                tr::shift_double_click(),
            ),
            (Icon::Pass, PinAction::Pass, tr::click_through(), "X"),
            (
                Icon::Hidden,
                PinAction::Hide,
                tr::hide(),
                tr::double_click(),
            ),
            (Icon::Trash, PinAction::Remove, tr::remove_pin(), "Delete"),
        ]
        .into_iter()
        .enumerate()
        {
            let rect = at(a, 8., 139. + i as f32 * 34.5, 242., 34.);
            let over = self.zone(rect, Action::Pin(pin.id, op));
            let danger = op == PinAction::Remove && over;
            let c = if danger { t.danger } else { t.text };
            if over {
                p.rect_filled(rect, 8, if danger { alpha(c, 24) } else { t.hover });
            }
            icon(
                &p,
                kind,
                rect.left_center() + vec2(19., 0.),
                17.,
                if over { c } else { t.icon },
            );
            text(
                &p,
                rect.left_center() + vec2(40., 0.),
                Align2::LEFT_CENTER,
                label,
                14.,
                c,
            );
            text(
                &p,
                rect.right_center() - vec2(11., 0.),
                Align2::RIGHT_CENTER,
                local_hint(shortcut),
                13.,
                t.muted,
            );
        }
    }
}

fn at_rect(base: Pos2, x: f32, y: f32) -> Rect {
    at(base, x, y, 32., 32.)
}
