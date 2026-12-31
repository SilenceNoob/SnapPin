use super::*;
use crate::{
    app::{Panel, Picker, PinAction, RecentAction, Setting},
    autostart::Status,
    i18n::{Language, tr},
    picture::{fit, uv},
};

impl View<'_> {
    pub(super) fn hub(&mut self, panel: Panel) {
        let screen = self.app.screen().rect;
        let size = vec2(608., 464.);
        let scale = (screen.size() / (size + Vec2::splat(24.)))
            .min_elem()
            .min(1.);
        // Scale only the control panel. Pins, screenshots and input regions
        // on other outputs keep their desktop coordinates.
        self.transform = TSTransform::new(screen.center().to_vec2() * (1. - scale), scale);
        let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("hub"));
        let desktop = self.p.clip_rect();
        self.p = self.p.clone().with_layer_id(layer);
        self.p.set_clip_rect(self.transform.inverse() * screen);
        self.p
            .rect_filled(self.p.clip_rect(), 0, C::from_black_alpha(40));
        self.scene.exclusive = true;
        self.scene.visible.push(screen);
        self.scene.input.push(screen);
        self.tip = None;
        let r = Rect::from_center_size(screen.center(), size);
        self.hub_contents(panel, r);
        self.p
            .ctx()
            .transform_layer_shapes_after_rounding(layer, self.transform);
        if let Some((anchor, _)) = &mut self.tip {
            *anchor = self.transform * *anchor;
        }
        self.p.set_clip_rect(desktop);
        self.transform = TSTransform::IDENTITY;
    }

    fn hub_contents(&mut self, panel: Panel, r: Rect) {
        let t = self.t;
        let a = r.min;
        let p = self.p.clone();
        shadow(&p, r, 20, 48);
        self.panel(r, 20);
        let heading = if panel == Panel::Home {
            p.image(
                self.app.artwork.logo.id(),
                at(a, 23., 21., 36., 36.),
                uv(),
                WHITE,
            );
            bold(
                &p,
                a + vec2(69., 38.),
                Align2::LEFT_CENTER,
                "SnapPin",
                21.,
                t.text,
            )
        } else {
            self.button(
                at(a, 20., 21., 36., 36.),
                Icon::Back,
                if panel == Panel::Shortcuts && self.app.shortcuts.review.is_some() {
                    Action::Shortcut(crate::shortcuts::Button::Back)
                } else if self.app.shortcuts_only {
                    Action::Dismiss
                } else if panel == Panel::Shortcuts {
                    Action::Panel(Panel::Settings)
                } else {
                    Action::Panel(Panel::Home)
                },
                tr::back(),
                false,
            );
            let title = match panel {
                Panel::Pins => tr::pins(),
                Panel::Recent => tr::recent(),
                Panel::Help => tr::shortcuts(),
                Panel::Settings => tr::preferences(),
                Panel::Shortcuts => tr::global_shortcuts(),
                Panel::Home => "SnapPin",
            };
            bold(
                &p,
                a + vec2(66., 39.),
                Align2::LEFT_CENTER,
                title,
                20.,
                t.text,
            )
        };
        if !self.app.shortcuts_only && panel != Panel::Shortcuts {
            self.button(
                at(a, 414., 21., 36., 36.),
                if t.light { Icon::Moon } else { Icon::Sun },
                Action::Setting(Setting::Light),
                if t.light {
                    tr::dark_theme()
                } else {
                    tr::light_theme()
                },
                false,
            );
            self.button(
                at(a, 456., 21., 36., 36.),
                Icon::Keyboard,
                Action::Panel(Panel::Help),
                tr::shortcuts(),
                panel == Panel::Help,
            );
            self.button(
                at(a, 498., 21., 36., 36.),
                Icon::Gear,
                Action::Panel(Panel::Settings),
                tr::preferences(),
                panel == Panel::Settings,
            );
            p.line_segment([a + vec2(542., 29.), a + vec2(542., 49.)], (1., t.divider));
        }
        self.button(
            at(a, 551., 21., 36., 36.),
            Icon::Close,
            Action::Dismiss,
            tr::dismiss_console(),
            false,
        );
        match panel {
            Panel::Shortcuts => return self.shortcut_settings(a, heading.right() + 16.),
            Panel::Home => self.home(a),
            Panel::Help => self.help(a),
            Panel::Settings => self.preferences(a),
            Panel::Pins | Panel::Recent => self.library(a, panel),
        }
        p.line_segment([a + vec2(24., 399.), a + vec2(584., 399.)], (1., t.divider));
        let pins = &self.app.pins;
        let visible = pins.iter().filter(|pin| self.app.is_visible(pin)).count();
        self.link(
            at(a, 16., 414., 132., 35.),
            Icon::Layers,
            Action::Panel(Panel::Pins),
            tr::pins(),
        );
        if !pins.is_empty() {
            let count = at(a, 114., 421., 27., 21.);
            p.rect_filled(count, 7, t.sub);
            mono(
                &p,
                count.center(),
                Align2::CENTER_CENTER,
                pins.len(),
                12.,
                t.icon,
            );
            self.link(
                at(a, 151., 414., 106., 35.),
                if visible == 0 {
                    Icon::Eye
                } else {
                    Icon::Hidden
                },
                Action::Toggle,
                if visible == 0 {
                    tr::show_all()
                } else {
                    tr::hide_all()
                },
            );
        }
        self.link(
            at(a, 307., 414., 108., 35.),
            Icon::Photo,
            Action::Pick(Picker::Image),
            tr::open_image(),
        );
        self.link(
            at(a, 423., 414., 111., 35.),
            Icon::Folder,
            Action::OpenFolder,
            tr::save_folder(),
        );
        self.button(
            at(a, 551., 413., 36., 36.),
            Icon::Exit,
            Action::Quit,
            tr::quit(),
            false,
        );
    }

    fn home(&mut self, a: Pos2) {
        let t = self.t;
        let p = self.p.clone();
        self.hero(at(a, 24., 77., 273., 138.), true);
        self.hero(at(a, 311., 77., 273., 138.), false);
        let history = &self.app.history.entries;
        icon(&p, Icon::History, a + vec2(34., 249.), 18., t.icon);
        bold(
            &p,
            a + vec2(51., 249.),
            Align2::LEFT_CENTER,
            tr::recent(),
            16.,
            t.text,
        );
        if !history.is_empty() {
            let all = at(a, 490., 231., 100., 36.);
            let over = self.zone(all, Action::Panel(Panel::Recent));
            let color = if over { t.text } else { t.muted };
            text(
                &p,
                a + vec2(562., 249.),
                Align2::RIGHT_CENTER,
                tr::view_all(),
                14.,
                color,
            );
            icon(&p, Icon::Forward, a + vec2(577., 249.), 16., color);
        }
        if history.is_empty() {
            let rect = at(a, 24., 274., 560., 104.);
            round_rect(&p, rect, 12, t.inset, t.divider);
            let c = rect.left_center() + vec2(130., 0.);
            let card = Rect::from_center_size(c + vec2(3., 2.), vec2(40., 32.));
            round_rect(&p, card.translate(vec2(-6., -6.)), 7, t.sub, t.border);
            round_rect(&p, card, 7, t.bg, t.border);
            icon(&p, Icon::Photo, card.center(), 21., t.muted);
            let (title, subtitle) = if self.app.settings.history {
                (tr::empty_recent(), tr::recent_hint())
            } else {
                (tr::history_paused(), tr::enable_history())
            };
            text(
                &p,
                rect.left_center() + vec2(176., -12.),
                Align2::LEFT_CENTER,
                title,
                15.,
                t.text,
            );
            text(
                &p,
                rect.left_center() + vec2(176., 13.),
                Align2::LEFT_CENTER,
                subtitle,
                13.,
                t.muted,
            );
        } else {
            for (i, h) in history.iter().take(3).enumerate() {
                let x = 24. + i as f32 * 190.;
                let r = at(a, x, 274., 180., 105.);
                let over = self.zone(r, Action::Recent(h.id, RecentAction::Pin));
                round_rect(&p, r, 12, t.inset, if over { t.icon } else { t.divider });
                let thumb = Rect::from_center_size(
                    r.center() - vec2(0., 10.),
                    fit(h.thumb.resolution_vec2(), vec2(162., 67.)),
                );
                p.image(h.thumb.id(), thumb, uv(), WHITE);
                let label = if over {
                    tr::click_to_pin().to_owned()
                } else {
                    format!("{} × {}", h.image.width(), h.image.height())
                };
                text(
                    &p,
                    r.left_bottom() + vec2(12., -14.),
                    Align2::LEFT_CENTER,
                    label,
                    12.,
                    if over { t.text } else { t.muted },
                );
                text(
                    &p,
                    r.right_bottom() - vec2(12., 14.),
                    Align2::RIGHT_CENTER,
                    &h.when,
                    12.,
                    t.muted,
                );
            }
        }
    }

    fn hero(&mut self, r: Rect, snip: bool) {
        let art = &self.app.artwork;
        let (action, glyph, label, detail, slot, local) = if snip {
            (
                Action::Snip,
                &art.scan,
                tr::capture(),
                tr::capture_hint(),
                0,
                "F1",
            )
        } else {
            (
                Action::Paste,
                &art.pin,
                tr::pin_clipboard(),
                tr::clipboard_hint(),
                1,
                "F3",
            )
        };
        let over = self.zone(r, action);
        let pressed = self.app.pressed == Some(action) && over;
        let p = &self.p;
        let t = self.t;
        let (start, end) = t.tile(over, pressed);
        let a = r.min + vec2(0., f32::from(pressed));
        gradient(p, r, 14., start, end);
        p.rect_stroke(
            r,
            14,
            (1., if over { t.icon } else { t.border }),
            StrokeKind::Inside,
        );
        let global = self.app.shortcuts.active_key(slot);
        let display = crate::shortcuts::display_key(global.unwrap_or(local));
        let key = display.as_ref();
        let wrapped;
        let (label_key, width, height) = if key.len() > 17
            && let Some(split) = key
                .match_indices('+')
                .map(|(i, _)| i + 1)
                .min_by_key(|i| i.abs_diff(key.len() / 2))
        {
            // Break long chords at a modifier boundary, clear of the artwork.
            let (first, second) = key.split_at(split);
            wrapped = format!("{first}\n{second}");
            (wrapped.as_str(), first.len().max(second.len()), 38.)
        } else {
            (key, key.len(), 23.)
        };
        let cap = at(
            a,
            21.,
            31.5 - height / 2.,
            (width as f32 * 7.5 + 14.).max(35.),
            height,
        );
        keycap(p, cap, label_key, t, t.icon);
        if global.is_some() && self.over(cap) {
            self.tip = Some((cap, tr::global_and_local(key, local)));
        }
        bold(
            p,
            a + vec2(21., 78.),
            Align2::LEFT_CENTER,
            label,
            20.,
            t.text,
        );
        text(
            p,
            a + vec2(21., 107.),
            Align2::LEFT_CENTER,
            detail,
            13.5,
            t.muted,
        );
        let at = a + vec2(
            205.,
            (if snip { 69. } else { 66. }) - if over && !pressed { 2. } else { 0. },
        );
        let image = Rect::from_center_size(at, Vec2::splat(if snip { 96. } else { 104. }));
        p.image(
            glyph.id(),
            image.translate(vec2(0., 2.)),
            uv(),
            C::from_black_alpha(39),
        );
        p.image(glyph.id(), image, uv(), t.artwork);
    }

    fn language_picker(&mut self, a: Pos2) {
        let p = self.p.clone();
        let t = self.t;
        let track = at(a, 168., 125., 404., 36.);
        text(
            &p,
            a + vec2(36., 143.),
            Align2::LEFT_CENTER,
            tr::language(),
            15.,
            t.text,
        );
        p.rect_filled(track, 10, t.sub);
        let width = track.width() / Language::ALL.len() as f32;
        for (i, language) in Language::ALL.into_iter().enumerate() {
            let cell = at(track.min, i as f32 * width, 0., width, track.height());
            let over = self.zone(cell, Action::Language(language));
            let r = cell.shrink(3.);
            let selected = self.app.settings.language == language;
            let color = if selected {
                p.rect_filled(r, 8, t.primary);
                t.on_primary
            } else if over {
                p.rect_filled(r, 8, t.hover);
                t.text
            } else {
                t.muted
            };
            text(
                &p,
                r.center(),
                Align2::CENTER_CENTER,
                language.label(),
                14.,
                color,
            );
        }
    }

    fn preference_row(&mut self, r: Rect, label: &str, desc: &str, action: Action) -> bool {
        let over = self.zone(r, action) && action != Action::Block;
        if over {
            self.p.rect_filled(r, 11, self.t.sub);
        }
        text(
            &self.p,
            r.left_center() + vec2(12., 0.),
            Align2::LEFT_CENTER,
            label,
            15.,
            self.t.text,
        );
        text(
            &self.p,
            r.left_center() + vec2(144., 0.),
            Align2::LEFT_CENTER,
            desc,
            14.,
            self.t.muted,
        );
        over
    }

    fn switch(&self, r: Rect, value: bool) {
        let t = self.t;
        let toggle = Rect::from_center_size(r.right_center() - vec2(32., 0.), vec2(39., 22.));
        self.p
            .rect_filled(toggle, 11, if value { t.primary } else { t.switch_off });
        self.p.circle_filled(
            toggle.center() + vec2(if value { 8.5 } else { -8.5 }, 0.),
            8.,
            if value { t.on_primary } else { WHITE },
        );
    }

    fn autostart_row(&mut self, r: Rect) {
        let label = tr::autostart();
        let center = r.right_center() - vec2(32., 0.);
        match &self.app.autostart {
            None => {
                self.preference_row(r, label, tr::checking(), Action::Block);
                icon(&self.p, Icon::More, center, 18., self.t.muted);
            }
            Some(Err(error)) => {
                if self.preference_row(r, label, tr::login_retry(), Action::Autostart) {
                    self.tip = Some((r, error.clone()));
                }
                icon(&self.p, Icon::Redo, center, 18., self.t.icon);
            }
            #[cfg(any(windows, target_os = "macos"))]
            Some(Ok(Status::NeedsApproval)) => {
                // The OS has blocked an existing registration. Offer removal
                // separately from the instructions for granting consent.
                self.preference_row(r, label, tr::login_approval(), Action::Block);
                self.button(
                    Rect::from_center_size(center, vec2(39., 28.)),
                    Icon::Undo,
                    Action::Autostart,
                    tr::login_remove(),
                    false,
                );
            }
            #[cfg(not(target_os = "macos"))]
            Some(Ok(Status::OtherCopy(path))) => {
                if self.preference_row(r, label, tr::login_other(), Action::Autostart) {
                    self.tip = Some((r, path.display().to_string()));
                }
                self.switch(r, true);
            }
            Some(Ok(status)) => {
                self.preference_row(r, label, tr::autostart_hint(), Action::Autostart);
                self.switch(r, *status == Status::On);
            }
        }
    }

    fn preferences(&mut self, a: Pos2) {
        let p = self.p.clone();
        let t = self.t;
        self.shortcut_link(at(a, 24., 76., 560., 41.));
        self.language_picker(a);
        let settings = &self.app.settings;
        for (i, (label, desc, setting, value)) in [
            (
                tr::magnifier(),
                tr::magnifier_hint(),
                Setting::Magnify,
                settings.magnifier,
            ),
            (
                tr::detect_windows(),
                tr::detect_hint(),
                Setting::Smart,
                settings.smart_select,
            ),
            (
                tr::pointer(),
                tr::pointer_hint(),
                Setting::Pointer,
                settings.include_pointer,
            ),
            (
                tr::history(),
                tr::history_hint(),
                Setting::History,
                settings.history,
            ),
            (
                tr::light_theme(),
                tr::theme_hint(),
                Setting::Light,
                settings.light,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let r = at(a, 24., 164. + i as f32 * 30., 560., 29.);
            self.preference_row(r, label, desc, Action::Setting(setting));
            self.switch(r, value);
        }
        self.autostart_row(at(a, 24., 314., 560., 29.));
        let custom = settings.save_dir.is_some();
        let path = at(a, 24., 348., if custom { 516. } else { 560. }, 40.);
        let over = self.zone(path, Action::Pick(Picker::Directory));
        p.rect_filled(path, 10, if over { t.hover } else { t.sub });
        icon(
            &p,
            Icon::Folder,
            path.left_center() + vec2(20., 0.),
            18.,
            t.muted,
        );
        let label = self.app.settings.dir().display().to_string();
        let clip = p.with_clip_rect(Rect::from_min_max(
            path.min + vec2(38., 2.),
            path.max - vec2(107., 2.),
        ));
        text(
            &clip,
            path.left_center() + vec2(40., 0.),
            Align2::LEFT_CENTER,
            label,
            14.,
            t.text,
        );
        text(
            &p,
            path.right_center() - vec2(36., 0.),
            Align2::RIGHT_CENTER,
            tr::change_folder(),
            13.,
            t.text,
        );
        icon(
            &p,
            Icon::Forward,
            path.right_center() - vec2(21., 0.),
            17.,
            t.muted,
        );
        if custom {
            self.button(
                at(a, 546., 350., 36., 36.),
                Icon::Undo,
                Action::DefaultDirectory,
                tr::reset_folder(),
                false,
            );
        }
    }

    fn help(&mut self, a: Pos2) {
        let p = &self.p;
        let t = self.t;
        let columns = [
            (
                tr::capture_section(),
                [
                    (tr::capture_or_pin(), "F1 / F3"),
                    (tr::select_screen(), "Ctrl + A"),
                    (tr::nudge(), tr::arrows()),
                    (tr::resize(), tr::shift_arrows()),
                    (tr::copy_color(), "C"),
                    (tr::copy_or_pin(), "Ctrl + C / T"),
                    (tr::save_png(), "Ctrl + S"),
                    (tr::undo_redo(), "Ctrl + Z / Y"),
                ],
            ),
            (
                tr::pin_section(),
                [
                    (tr::move_zoom(), tr::drag_scroll()),
                    (tr::opacity(), tr::ctrl_scroll()),
                    (tr::resume_edit(), tr::space()),
                    (tr::rotate_flip(), tr::transform_keys()),
                    (tr::reset_size(), "0"),
                    (tr::collapse(), tr::shift_double_click()),
                    (tr::hide_temporarily(), tr::double_click()),
                    (tr::click_through(), "X"),
                ],
            ),
        ];
        for (i, (title, items)) in columns.into_iter().enumerate() {
            let x = 24. + i as f32 * 286.;
            p.rect_filled(at(a, x, 75., 274., 270.), 14, t.sub);
            bold(
                p,
                a + vec2(x + 16., 98.),
                Align2::LEFT_CENTER,
                title,
                15.,
                t.text,
            );
            for (j, (desc, key)) in items.into_iter().enumerate() {
                let y = 129. + j as f32 * 28.;
                text(
                    p,
                    a + vec2(x + 16., y),
                    Align2::LEFT_CENTER,
                    desc,
                    14.,
                    t.text,
                );
                text(
                    p,
                    a + vec2(x + 258., y),
                    Align2::RIGHT_CENTER,
                    local_hint(key),
                    14.,
                    t.muted,
                );
            }
        }
        self.shortcut_link(at(a, 24., 351., 560., 39.));
    }

    fn library(&mut self, a: Pos2, panel: Panel) {
        let t = self.t;
        let p = self.p.clone();
        let page = self.app.page;
        let is_pins = panel == Panel::Pins;
        let count = if is_pins {
            self.app.pins.len()
        } else {
            self.app.history.entries.len()
        };
        if count == 0 {
            let center = a + vec2(304., 185.);
            p.circle_filled(center, 34., t.sub);
            icon(
                &p,
                if is_pins { Icon::Layers } else { Icon::History },
                center,
                30.,
                t.text,
            );
            bold(
                &p,
                center + vec2(0., 66.),
                Align2::CENTER_CENTER,
                if is_pins {
                    tr::no_pins()
                } else {
                    tr::no_history()
                },
                18.,
                t.text,
            );
            text(
                &p,
                center + vec2(0., 101.),
                Align2::CENTER_CENTER,
                local_hint(if is_pins {
                    tr::pin_hint()
                } else {
                    tr::session_hint()
                }),
                14.,
                t.muted,
            );
            return;
        }
        for i in 0..4 {
            let index = page * 4 + i;
            if index >= count {
                break;
            }
            let r = at(a, 24., 75. + i as f32 * 66., 560., 60.);
            let (tex, label, detail, actions, main) = if is_pins {
                let pin = &self.app.pins[count - 1 - index];
                let act = |op| Action::Pin(pin.id, op);
                let status = if !self.app.is_visible(pin) {
                    tr::hidden()
                } else if pin.passthrough {
                    tr::click_through()
                } else {
                    tr::visible()
                };
                (
                    &pin.tex,
                    format!("{} × {}", pin.image.width(), pin.image.height()),
                    tr::pin_summary(status, pin.opacity * 100.),
                    vec![
                        (Icon::Locate, act(PinAction::Locate), tr::locate()),
                        (
                            if pin.passthrough {
                                Icon::Unlock
                            } else {
                                Icon::Pass
                            },
                            act(PinAction::Pass),
                            if pin.passthrough {
                                tr::disable_pass()
                            } else {
                                tr::click_through()
                            },
                        ),
                        (
                            if self.app.is_visible(pin) {
                                Icon::Hidden
                            } else {
                                Icon::Eye
                            },
                            act(PinAction::Hide),
                            tr::toggle(),
                        ),
                        (Icon::Copy, act(PinAction::Copy), tr::copy()),
                        (Icon::Trash, act(PinAction::Remove), tr::remove_pin()),
                    ],
                    act(PinAction::Locate),
                )
            } else {
                let h = &self.app.history.entries[index];
                let act = |op| Action::Recent(h.id, op);
                (
                    &h.thumb,
                    format!("{} × {}", h.image.width(), h.image.height()),
                    h.when.clone(),
                    vec![
                        (Icon::Pin, act(RecentAction::Pin), tr::pin()),
                        (Icon::Edit, act(RecentAction::Edit), tr::resume_edit()),
                        (Icon::Save, act(RecentAction::Save), tr::save()),
                        (Icon::Copy, act(RecentAction::Copy), tr::copy()),
                        (Icon::Trash, act(RecentAction::Remove), tr::remove_recent()),
                    ],
                    act(RecentAction::Pin),
                )
            };
            let over = self.zone(r, main);
            p.rect_filled(r, 12, if over { t.hover } else { t.sub });
            let thumb = Rect::from_center_size(
                r.left_center() + vec2(52., 0.),
                fit(tex.resolution_vec2(), vec2(80., 44.)),
            );
            p.image(tex.id(), thumb, uv(), WHITE);
            text(
                &p,
                r.left_center() + vec2(110., -10.),
                Align2::LEFT_CENTER,
                label,
                14.,
                t.text,
            );
            text(
                &p,
                r.left_center() + vec2(110., 11.),
                Align2::LEFT_CENTER,
                detail,
                12.5,
                t.muted,
            );
            for (j, (ic, action, hint)) in actions.into_iter().enumerate() {
                self.button(
                    at(r.min, 354. + j as f32 * 40., 13., 34., 34.),
                    ic,
                    action,
                    hint,
                    false,
                );
            }
        }
        if is_pins {
            self.link(
                at(a, 18., 346., 111., 36.),
                Icon::Locate,
                Action::Restore,
                tr::restore_all(),
            );
            self.link(
                at(a, 139., 346., 186., 36.),
                Icon::Unlock,
                Action::Unlock,
                tr::disable_pass(),
            );
        } else {
            self.link(
                at(a, 18., 346., 192., 36.),
                Icon::Trash,
                Action::Clear,
                if self.app.confirm_clear {
                    tr::confirm_clear()
                } else {
                    tr::clear_history()
                },
            );
        }
        let pages = self.app.page_count();
        self.button(
            at(a, 450., 346., 34., 34.),
            Icon::Back,
            if page > 0 {
                Action::Page(-1)
            } else {
                Action::Block
            },
            tr::previous_page(),
            false,
        );
        mono(
            &p,
            a + vec2(517., 363.),
            Align2::CENTER_CENTER,
            format!("{} / {pages}", page + 1),
            13.,
            t.muted,
        );
        self.button(
            at(a, 550., 346., 34., 34.),
            Icon::Forward,
            if page + 1 < pages {
                Action::Page(1)
            } else {
                Action::Block
            },
            tr::next_page(),
            false,
        );
    }
}
