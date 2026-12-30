use super::*;
use crate::i18n::tr;
use crate::{
    app::Panel,
    shortcuts::{Bindings, Button, Review, labels},
};

const ICONS: [Icon; 6] = [
    Icon::Scan,
    Icon::Pin,
    Icon::Eye,
    Icon::Locate,
    Icon::Layers,
    Icon::Unlock,
];

impl View<'_> {
    pub(super) fn shortcut_link(&mut self, r: Rect) {
        let t = self.t;
        let over = self.zone(r, Action::Panel(Panel::Shortcuts));
        self.p
            .rect_filled(r, 10, if over { t.hover } else { t.sub });
        icon(
            &self.p,
            Icon::Keyboard,
            r.left_center() + vec2(21., 0.),
            19.,
            t.text,
        );
        bold(
            &self.p,
            r.left_center() + vec2(42., 0.),
            Align2::LEFT_CENTER,
            tr::global_shortcuts(),
            15.,
            t.text,
        );
        text(
            &self.p,
            r.right_center() - vec2(37., 0.),
            Align2::RIGHT_CENTER,
            tr::shortcuts_hint(),
            13.,
            t.muted,
        );
        icon(
            &self.p,
            Icon::Forward,
            r.right_center() - vec2(18., 0.),
            16.,
            t.text,
        );
    }

    fn shortcut_button(
        &mut self,
        r: Rect,
        action: Button,
        label: &str,
        primary: bool,
        enabled: bool,
    ) {
        let t = self.t;
        let over = enabled && self.zone(r, Action::Shortcut(action));
        let danger = action == Button::Disable
            || (action == Button::Confirm && self.app.shortcuts.review == Some(Review::Disable));
        let (bg, fg) = if !enabled {
            (t.sub, t.disabled)
        } else if danger && primary {
            let fill = if over {
                t.danger.lerp_to_gamma(t.text, 0.1)
            } else {
                t.danger
            };
            (fill, t.on_primary)
        } else if primary {
            t.action(over)
        } else if danger && over {
            (alpha(t.danger, 20), t.danger)
        } else {
            (if over { t.hover } else { t.sub }, t.text)
        };
        self.p.rect_filled(r, 9, bg);
        if primary {
            bold(&self.p, r.center(), Align2::CENTER_CENTER, label, 14., fg);
        } else {
            text(&self.p, r.center(), Align2::CENTER_CENTER, label, 14., fg);
        }
    }

    pub(super) fn shortcut_settings(&mut self, a: Pos2, status_x: f32) {
        let keys = &self.app.shortcuts;
        let t = self.t;
        let p = self.p.clone();
        let busy = keys.busy;
        let editable = !busy && keys.report.is_some();
        let enabled = keys.active().is_some();
        let status = if busy && keys.review.is_none() {
            tr::checking()
        } else if enabled {
            tr::enabled()
        } else if keys.report.is_none() {
            tr::unavailable()
        } else {
            tr::disabled()
        };
        let width = p
            .layout_no_wrap(status.into(), FontId::proportional(12.5), t.text)
            .size()
            .x;
        let tag = at(a, status_x - a.x, 26., (width + 34.).max(72.), 26.);
        p.rect_filled(tag, 13, if enabled { t.primary } else { t.sub });
        let ink = if enabled { t.on_primary } else { t.muted };
        p.circle_filled(tag.left_center() + vec2(13., 0.), 3., ink);
        text(
            &p,
            tag.center() + vec2(6., 0.),
            Align2::CENTER_CENTER,
            status,
            12.5,
            ink,
        );
        p.line_segment([a + vec2(24., 399.), a + vec2(584., 399.)], (1., t.divider));
        if let Some(op) = keys.review {
            self.review_shortcuts(a, op);
            return;
        }
        if busy {
            text(
                &p,
                a + vec2(522., 39.),
                Align2::RIGHT_CENTER,
                tr::reading_settings(),
                13.,
                t.muted,
            );
        } else {
            self.link(
                at(a, 422., 21., 108., 36.),
                Icon::History,
                Action::Shortcut(Button::Refresh),
                tr::refresh(),
            );
        }

        let rows = at(a, 24., 76., 560., 264.);
        round_rect(&p, rows, 13, t.inset, t.divider);
        let mut first_conflict = None;
        for (i, (&label, icon_id)) in labels().iter().zip(ICONS).enumerate() {
            let row = at(rows.min, 0., i as f32 * 44., rows.width(), 44.);
            let center = row.left_center();
            if i > 0 {
                p.line_segment(
                    [
                        row.left_top() + vec2(14., 0.),
                        row.right_top() - vec2(14., 0.),
                    ],
                    (1., t.divider),
                );
            }
            let chord = keys.draft.0[i].as_ref();
            let issue = keys
                .report
                .as_ref()
                .and_then(|v| keys.draft.conflict(i, &v.used));
            let editing = keys.recording == Some(i);
            let ink = if issue.is_some() && !editing {
                t.danger
            } else {
                t.text
            };
            icon(
                &p,
                icon_id,
                center + vec2(23., 0.),
                18.,
                if editing { t.text } else { t.icon },
            );
            text(
                &p,
                center + vec2(46., 0.),
                Align2::LEFT_CENTER,
                label,
                14.5,
                ink,
            );
            if let Some(reason) = issue.as_ref() {
                first_conflict.get_or_insert_with(|| format!("{label} · {reason}"));
                text(
                    &p,
                    center + vec2(217., 0.),
                    Align2::RIGHT_CENTER,
                    tr::conflict(),
                    12.,
                    ink,
                );
            }
            let keybox = at(row.min, 243., 6., 274., 32.);
            let over = editable && self.zone(keybox, Action::Shortcut(Button::Record(i)));
            let edge = if editing || issue.is_some() {
                ink
            } else if over {
                t.text
            } else {
                t.border
            };
            if editing {
                round_rect(&p, keybox, 8, t.selected, edge);
                text(
                    &p,
                    keybox.center(),
                    Align2::CENTER_CENTER,
                    tr::press_keys(),
                    14.,
                    t.text,
                );
            } else {
                if over || issue.is_some() {
                    round_rect(&p, keybox, 8, t.hover, edge);
                }
                if let Some(key) = chord {
                    self.draw_chord(keybox, &key.display(), ink);
                } else {
                    text(
                        &p,
                        keybox.center(),
                        Align2::CENTER_CENTER,
                        if over { tr::record() } else { tr::unassigned() },
                        13.,
                        if over { t.text } else { t.muted },
                    );
                }
            }
            if chord.is_some() && editable {
                self.button(
                    at(row.min, 521., 6., 32., 32.),
                    Icon::Close,
                    Action::Shortcut(Button::Clear(i)),
                    tr::clear_binding(),
                    false,
                );
            }
        }

        let (message, error) = if let Some(pair) = &keys.message {
            pair.clone()
        } else if busy {
            (tr::checking_keys().to_owned(), false)
        } else if keys.recording.is_some() {
            (tr::record_hint().to_owned(), false)
        } else if let Some(conflict) = first_conflict {
            (conflict, true)
        } else if let Some(r) = &keys.report
            && r.enabled
                .as_ref()
                .is_some_and(|s| s.executable != r.executable)
        {
            (tr::path_changed().to_owned(), false)
        } else if keys.draft.count() == 0 {
            (tr::set_or_disable().to_owned(), false)
        } else if enabled && keys.current() != keys.report.as_ref().unwrap().enabled {
            (tr::changes_pending().to_owned(), false)
        } else {
            (tr::key_hint().to_owned(), false)
        };
        let color = if error { t.danger } else { t.muted };
        let galley = p.layout(message, FontId::proportional(13.), color, 548.);
        let info = at(a, 30., 344., 548., 52.);
        p.with_clip_rect(info).galley(
            info.left_center() - vec2(0., galley.size().y * 0.5),
            galley,
            color,
        );
        self.shortcut_button(
            at(a, 24., 411., 98., 39.),
            Button::Recommended,
            tr::recommended(),
            false,
            editable,
        );
        self.shortcut_button(
            at(a, 130., 411., 106., 39.),
            Button::Classic,
            tr::classic(),
            false,
            editable,
        );
        if enabled {
            self.shortcut_button(
                at(a, 246., 411., 64., 39.),
                Button::Disable,
                tr::disable(),
                false,
                !busy,
            );
        }
        self.shortcut_button(
            at(a, 451., 411., 133., 39.),
            Button::Review,
            if enabled {
                tr::review_changes()
            } else {
                tr::review_enable()
            },
            true,
            keys.can_apply(),
        );
    }

    fn draw_chord(&self, rect: Rect, key: &str, color: C) {
        let p = &self.p;
        let t = self.t;
        let names: Vec<_> = key.split('+').collect();
        let width = |s: &str| (s.len() as f32 * 7.3 + 14.).max(27.);
        let total = names.iter().map(|s| width(s) + 14.).sum::<f32>() - 14.;
        if total > rect.width() - 10. {
            text(
                p,
                rect.center(),
                Align2::CENTER_CENTER,
                key.replace('+', " + "),
                13.,
                color,
            );
            return;
        }
        let mut x = rect.center().x - total * 0.5;
        for (i, name) in names.into_iter().enumerate() {
            if i > 0 {
                text(
                    p,
                    pos2(x - 7., rect.center().y),
                    Align2::CENTER_CENTER,
                    "+",
                    12.,
                    t.muted,
                );
            }
            let r = Rect::from_min_size(pos2(x, rect.center().y - 12.), vec2(width(name), 24.));
            keycap(p, r, name, t, color);
            x += r.width() + 14.;
        }
    }

    fn review_shortcuts(&mut self, a: Pos2, op: Review) {
        let keys = &self.app.shortcuts;
        let Some(report) = &keys.report else { return };
        let t = self.t;
        let p = self.p.clone();
        let (title, label, _linux_desc): (&str, &str, &str) = match op {
            Review::Enable => (
                tr::confirm_enable_title(),
                tr::confirm_enable(),
                tr::niri_enable_hint(),
            ),
            Review::Update => (
                tr::confirm_update_title(),
                tr::apply_changes(),
                tr::niri_update_hint(),
            ),
            Review::Disable => (
                tr::confirm_disable_title(),
                tr::confirm_disable(),
                tr::niri_disable_hint(),
            ),
        };
        #[cfg(target_os = "linux")]
        let desc = _linux_desc;
        #[cfg(not(target_os = "linux"))]
        let desc = match op {
            Review::Enable => tr::register_hint(),
            Review::Update => tr::update_hint(),
            Review::Disable => tr::unregister_hint(),
        };
        bold(
            &p,
            a + vec2(26., 91.),
            Align2::LEFT_CENTER,
            title,
            17.,
            t.text,
        );
        text(
            &p,
            a + vec2(26., 120.),
            Align2::LEFT_CENTER,
            desc,
            13.5,
            t.muted,
        );
        let (bindings, executable): (&Bindings, _) = if op == Review::Disable {
            let current = keys.active().unwrap();
            (&current.bindings, &current.executable)
        } else {
            (&keys.draft, &report.executable)
        };
        let grid = at(a, 24., 143., 560., 116.);
        p.rect_filled(grid, 14, t.sub);
        for (i, (title, key)) in labels().iter().zip(&bindings.0).enumerate() {
            let left = grid.min + vec2(15. + (i % 2) as f32 * 277., 21. + (i / 2) as f32 * 37.);
            let label = text(&p, left, Align2::LEFT_CENTER, title, 13., t.muted);
            let display = key.as_ref().map(|v| v.display());
            let name = display.as_deref().unwrap_or("—");
            let available = 250. - label.width() - 10.;
            let size = (available / (name.chars().count() as f32 * 0.61)).min(12.5);
            mono(
                &p,
                left + vec2(250., 0.),
                Align2::RIGHT_CENTER,
                name,
                size,
                if key.is_some() { t.text } else { t.muted },
            );
        }
        #[cfg(target_os = "linux")]
        let child = report.config.with_file_name("snappin-hotkeys.kdl");
        #[cfg(target_os = "linux")]
        let paths = [
            (tr::main_config(), &report.config),
            (tr::key_file(), &child),
            (tr::launcher(), executable),
        ];
        #[cfg(not(target_os = "linux"))]
        let paths = [
            (tr::key_file(), &report.config),
            (tr::current_app(), executable),
        ];
        for (i, (name, path)) in paths.into_iter().enumerate() {
            let origin = a + vec2(28., 284. + i as f32 * 26.);
            text(&p, origin, Align2::LEFT_CENTER, name, 13., t.muted);
            let r = Rect::from_min_size(origin + vec2(84., -12.), vec2(466., 24.));
            let full = path.to_string_lossy();
            let label = if full.chars().count() > 62 {
                format!(
                    "…{}",
                    full.chars()
                        .skip(full.chars().count() - 61)
                        .collect::<String>()
                )
            } else {
                full.to_string()
            };
            p.with_clip_rect(r).text(
                r.left_center(),
                Align2::LEFT_CENTER,
                label,
                FontId::monospace(12.),
                t.text,
            );
            if self.over(r) {
                self.tip = Some((r, full.to_string()));
            }
        }
        let note = if op == Review::Disable {
            tr::disabled_hint()
        } else if cfg!(target_os = "linux") {
            tr::niri_reload_hint()
        } else {
            tr::runtime_hint()
        };
        text(
            &p,
            a + vec2(28., 372.),
            Align2::LEFT_CENTER,
            note,
            13.,
            t.muted,
        );
        // A double click on Review or Disable must never confirm a write.
        self.shortcut_button(
            at(a, 460., 411., 124., 39.),
            Button::Back,
            tr::revise(),
            false,
            !keys.busy,
        );
        self.shortcut_button(
            at(a, 320., 411., 130., 39.),
            Button::Confirm,
            if keys.busy { tr::validating() } else { label },
            true,
            !keys.busy,
        );
    }
}
