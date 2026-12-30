use super::*;
use crate::{
    app::Panel,
    shortcuts::{Bindings, Button, LABELS, Review},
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
            "全局快捷键",
            15.,
            t.text,
        );
        text(
            &self.p,
            r.right_center() - vec2(37., 0.),
            Align2::RIGHT_CENTER,
            "设置截图、钉图等桌面按键",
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

    pub(super) fn shortcut_settings(&mut self, a: Pos2) {
        let keys = &self.app.shortcuts;
        let t = self.t;
        let p = self.p.clone();
        let busy = keys.busy;
        let editable = !busy && keys.report.is_some();
        let enabled = keys.active().is_some();
        let status = if busy && keys.review.is_none() {
            "检测中"
        } else if enabled {
            "已启用"
        } else if keys.report.is_none() {
            "不可用"
        } else {
            "未启用"
        };
        let tag = at(a, 193., 26., 72., 26.);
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
                "正在读取配置",
                13.,
                t.muted,
            );
        } else {
            self.link(
                at(a, 422., 21., 108., 36.),
                Icon::History,
                Action::Shortcut(Button::Refresh),
                "重新检测",
            );
        }

        let rows = at(a, 24., 76., 560., 264.);
        round_rect(&p, rows, 13, t.inset, t.divider);
        let mut first_conflict = None;
        for (i, (&label, icon_id)) in LABELS.iter().zip(ICONS).enumerate() {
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
                    "冲突",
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
                    "请按下组合键…",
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
                        if over { "点击录入" } else { "未设置" },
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
                    "清除这项绑定",
                    false,
                );
            }
        }

        let (message, error) = if let Some(pair) = &keys.message {
            pair.clone()
        } else if busy {
            ("正在检查快捷键设置…".to_owned(), false)
        } else if keys.recording.is_some() {
            (
                "按 Esc 取消，退格清除。15 秒后自动结束录入。".to_owned(),
                false,
            )
        } else if let Some(conflict) = first_conflict {
            (conflict, true)
        } else if let Some(r) = &keys.report
            && r.enabled
                .as_ref()
                .is_some_and(|s| s.executable != r.executable)
        {
            ("启动路径已改变，请检查并应用新路径。".to_owned(), false)
        } else if keys.draft.count() == 0 {
            (
                "请设置一个快捷键，或点“停用”移除已启用的绑定。".to_owned(),
                false,
            )
        } else if enabled && keys.current() != keys.report.as_ref().unwrap().enabled {
            ("更改尚未生效，请检查后应用。".to_owned(), false)
        } else {
            (
                "点击右侧键位录入组合键。全局按键会优先于应用内快捷键。".to_owned(),
                false,
            )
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
            "推荐键位",
            false,
            editable,
        );
        self.shortcut_button(
            at(a, 130., 411., 106., 39.),
            Button::Classic,
            "F1 / F3 方案",
            false,
            editable,
        );
        if enabled {
            self.shortcut_button(
                at(a, 246., 411., 64., 39.),
                Button::Disable,
                "停用",
                false,
                !busy,
            );
        }
        self.shortcut_button(
            at(a, 451., 411., 133., 39.),
            Button::Review,
            if enabled {
                "检查更改"
            } else {
                "检查并启用"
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
                "确认启用全局快捷键",
                "确认启用",
                "首次启用会备份主配置，并在开头添加一行可选引用。",
            ),
            Review::Update => (
                "确认更新全局快捷键",
                "应用更改",
                "只更新 SnapPin 的快捷键文件，其他 niri 配置保持不变。",
            ),
            Review::Disable => (
                "确认停用全局快捷键",
                "确认停用",
                "移除 SnapPin 的引用和快捷键文件，保留原配置备份。",
            ),
        };
        #[cfg(target_os = "linux")]
        let desc = _linux_desc;
        #[cfg(not(target_os = "linux"))]
        let desc = match op {
            Review::Enable => "向系统注册以下组合键。其他程序可能无法继续使用相同按键。",
            Review::Update => "先检查新键位，注册失败时保留原有快捷键。",
            Review::Disable => "立即释放以下按键，下次启动时也不会再注册。",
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
        for (i, (title, key)) in LABELS.iter().zip(&bindings.0).enumerate() {
            let left = grid.min + vec2(15. + (i % 2) as f32 * 277., 21. + (i / 2) as f32 * 37.);
            text(&p, left, Align2::LEFT_CENTER, title, 13., t.muted);
            let display = key.as_ref().map(|v| v.display());
            let name = display.as_deref().unwrap_or("—");
            let size = (152. / (name.len() as f32 * 0.61)).min(12.5);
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
            ("主配置", &report.config),
            ("按键文件", &child),
            ("启动程序", executable),
        ];
        #[cfg(not(target_os = "linux"))]
        let paths = [("按键文件", &report.config), ("当前程序", executable)];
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
            "停用后仍可使用控制台内的快捷键。"
        } else if cfg!(target_os = "linux") {
            "niri 将自动重载。退出 SnapPin 后这些按键仍会启动程序。"
        } else {
            "快捷键仅在 SnapPin 运行时生效，下次打开时自动恢复。"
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
            "返回修改",
            false,
            !keys.busy,
        );
        self.shortcut_button(
            at(a, 320., 411., 130., 39.),
            Button::Confirm,
            if keys.busy { "正在校验…" } else { label },
            true,
            !keys.busy,
        );
    }
}
