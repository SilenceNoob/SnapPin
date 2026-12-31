//! Immediate-mode egui UI. Widgets register their logical hit regions in
//! painting order. Native windows and Wayland use the same input regions.
mod capture;
mod hub;
mod icons;
mod pins;
mod shortcuts;
mod theme;

use crate::{
    app::{Action, App, Scene},
    desktop::{keep_inside, nearest},
};
use egui::emath::TSTransform;
use egui::{
    Align2, Color32 as C, CursorIcon, FontFamily, FontId, Painter, Pos2, Rect, Shadow, Stroke,
    StrokeKind, Ui, Vec2, pos2, vec2,
};
use icons::{Icon, icon};
use theme::Theme;

const WHITE: C = C::WHITE;

// This applies to built-in actions only. Never rewrite a user-defined global
// binding, where Control and Command have distinct meanings.
fn local_hint(label: &str) -> std::borrow::Cow<'_, str> {
    #[cfg(target_os = "macos")]
    if label.contains("Ctrl") {
        return label.replace("Ctrl", "Cmd").into();
    }
    label.into()
}

// The hub and the tray use the same rasterization of assets/snappin.svg.
pub(crate) fn app_icon() -> image::RgbaImage {
    image::load_from_memory(include_bytes!("../../assets/tray.png"))
        .expect("bundled SnapPin icon")
        .into_rgba8()
}

/// Static, pre-rendered metal glyphs. The compositor only sees egui textures.
/// Mipmaps preserve fine edges when scaling down on low-density displays.
pub(crate) struct Artwork {
    logo: egui::TextureHandle,
    scan: egui::TextureHandle,
    pin: egui::TextureHandle,
}

impl Artwork {
    pub(crate) fn load(ctx: &egui::Context) -> Self {
        let upload = |name, data: image::RgbaImage| {
            let size = [data.width() as usize, data.height() as usize];
            ctx.load_texture(
                name,
                egui::ColorImage::from_rgba_unmultiplied(size, &data),
                egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear)),
            )
        };
        let glyph = |bytes| {
            image::load_from_memory(bytes)
                .expect("bundled control panel artwork")
                .into_rgba8()
        };
        Self {
            logo: upload("snappin-logo", app_icon()),
            scan: upload(
                "snappin-scan",
                glyph(include_bytes!("../../assets/scan.png")),
            ),
            pin: upload("snappin-pin", glyph(include_bytes!("../../assets/pin.png"))),
        }
    }
}

fn rgb(r: u8, g: u8, b: u8) -> C {
    C::from_rgb(r, g, b)
}
fn alpha(color: C, a: u8) -> C {
    C::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a)
}
fn at(origin: Pos2, x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(origin + vec2(x, y), vec2(w, h))
}
fn round_rect(p: &Painter, r: Rect, radius: u8, fill: C, border: C) {
    p.rect(r, radius, fill, Stroke::new(1., border), StrokeKind::Inside);
}
fn shadow(p: &Painter, r: Rect, radius: u8, blur: u8) {
    p.add(
        Shadow {
            offset: [0, (blur / 4) as i8],
            blur,
            spread: 0,
            color: C::from_black_alpha(82),
        }
        .as_shape(r, radius),
    );
}

fn keycap(p: &Painter, r: Rect, name: &str, t: Theme, ink: C) {
    // A one-point lip separates keyboard shortcuts from clickable buttons.
    p.rect_filled(r.translate(vec2(0., 1.)), 6, t.border);
    round_rect(p, r, 6, t.bg, t.border);
    mono(p, r.center(), Align2::CENTER_CENTER, name, 12.5, ink);
}

fn text(p: &Painter, at: Pos2, align: Align2, s: impl ToString, size: f32, c: C) -> Rect {
    p.text(at, align, s, FontId::proportional(size), c)
}
fn bold(p: &Painter, at: Pos2, align: Align2, s: impl ToString, size: f32, c: C) -> Rect {
    p.text(
        at,
        align,
        s,
        FontId::new(size, FontFamily::Name("heading".into())),
        c,
    )
}
fn mono(p: &Painter, at: Pos2, align: Align2, s: impl ToString, size: f32, c: C) -> Rect {
    p.text(at, align, s, FontId::monospace(size), c)
}

fn gradient(p: &Painter, r: Rect, radius: f32, start: C, end: C) {
    let mut mesh = egui::Mesh::default();
    for (corner, base) in [
        (r.left_top() + vec2(radius, radius), 180.),
        (r.right_top() + vec2(-radius, radius), 270.),
        (r.right_bottom() + vec2(-radius, -radius), 0.),
        (r.left_bottom() + vec2(radius, -radius), 90.),
    ] {
        for step in 0..=10 {
            let v = corner + Vec2::angled((base + 9. * step as f32).to_radians()) * radius;
            let pct = (v - r.min) / r.size();
            let f = pct.x * 0.72 + pct.y * 0.28;
            mesh.colored_vertex(v, start.lerp_to_gamma(end, f));
        }
    }
    for i in 2..mesh.vertices.len() as u32 {
        mesh.add_triangle(0, i - 1, i);
    }
    p.add(mesh);
}

struct View<'a> {
    p: Painter,
    app: &'a App,
    t: Theme,
    scene: Scene,
    tip: Option<(Rect, String)>,
    transform: TSTransform,
}

impl View<'_> {
    fn panel(&mut self, r: Rect, radius: u8) {
        shadow(&self.p, r, radius, 18);
        round_rect(&self.p, r, radius, self.t.bg, self.t.border);
        self.scene.visible.push(self.transform * r.expand(32.));
        self.scene.input.push(self.transform * r);
        self.zone(r, Action::Block);
    }

    fn over(&self, r: Rect) -> bool {
        self.app
            .pointer
            .is_some_and(|p| (self.transform * r).contains(p))
    }
    fn zone(&mut self, r: Rect, action: Action) -> bool {
        self.scene.controls.push((self.transform * r, action));
        let over = self.over(r);
        if over && action != Action::Block {
            self.p.ctx().set_cursor_icon(CursorIcon::PointingHand)
        }
        over
    }

    fn button(&mut self, r: Rect, ic: Icon, action: Action, hint: &str, selected: bool) {
        let t = self.t;
        let over = self.zone(r, action);
        let danger = matches!(ic, Icon::Trash | Icon::Exit)
            || matches!(action, Action::Pin(_, crate::app::PinAction::Remove));
        let fg = if action == Action::Block {
            t.disabled
        } else if over && danger {
            t.danger
        } else if selected {
            t.on_primary
        } else if over {
            t.text
        } else {
            t.icon
        };
        if selected || (over && action != Action::Block) {
            self.p.rect_filled(
                r,
                8,
                if selected {
                    t.primary
                } else if danger {
                    alpha(t.danger, 22)
                } else {
                    t.hover
                },
            );
        }
        let size = if self.app.pressed == Some(action) && over {
            17.
        } else {
            19.
        };
        icon(&self.p, ic, r.center(), size, fg);
        if over && !hint.is_empty() && action != Action::Block {
            self.tip = Some((r, local_hint(hint).into_owned()))
        }
    }

    fn link(&mut self, r: Rect, ic: Icon, action: Action, label: &str) {
        let over = self.zone(r, action);
        let color = if over && matches!(ic, Icon::Trash) {
            self.t.danger
        } else if over {
            self.t.text
        } else {
            self.t.icon
        };
        if over {
            self.p.rect_filled(r, 8, self.t.sub);
        }
        icon(&self.p, ic, r.left_center() + vec2(17., 0.), 17., color);
        text(
            &self.p,
            r.left_center() + vec2(33., 0.),
            Align2::LEFT_CENTER,
            label,
            14.,
            color,
        );
    }

    fn tooltip(&mut self) {
        let Some((anchor, label)) = self.tip.take() else {
            return;
        };
        let screen = nearest(&self.app.screens, anchor.center()).rect.shrink(8.);
        // Settings can show a full executable path or a system error.
        let galley = self.p.layout(
            label,
            FontId::proportional(13.),
            self.t.text,
            (screen.width() - 20.).clamp(80., 520.),
        );
        let size = galley.size() + vec2(20., 12.);
        let mut center = anchor.center_top() - vec2(0., size.y / 2. + 11.);
        if center.y - size.y / 2. < screen.top() {
            center.y = anchor.bottom() + size.y / 2. + 11.;
        }
        let r = keep_inside(Rect::from_center_size(center, size), screen);
        self.scene.visible.push(r.expand(8.));
        shadow(&self.p, r, 8, 10);
        round_rect(&self.p, r, 8, self.t.bg, self.t.border);
        self.p.galley(r.min + vec2(10., 6.), galley, self.t.text);
    }

    fn notification(&mut self) {
        let Some(n) = &self.app.toast else { return };
        let screen = self.app.screen().rect;
        let galley = self.p.layout(
            n.message.clone(),
            FontId::proportional(14.),
            self.t.text,
            (screen.width() - 80.).clamp(100., 560.),
        );
        let size = galley.size() + vec2(62., 24.);
        let r = Rect::from_center_size(screen.center_bottom() - vec2(0., 62. + size.y * 0.5), size);
        self.scene.visible.push(r.expand(24.));
        shadow(&self.p, r, 14, 20);
        round_rect(&self.p, r, 14, self.t.bg, self.t.border);
        let c = if n.error { self.t.danger } else { self.t.text };
        let at = r.left_center() + vec2(23., 0.);
        self.p.circle_filled(at, 11., alpha(c, 25));
        icon(
            &self.p,
            if n.error { Icon::Close } else { Icon::Check },
            at,
            15.,
            c,
        );
        self.p.galley(r.min + vec2(43., 12.), galley, self.t.text);
    }
}

pub fn paint(app: &App, ui: &mut Ui) -> Scene {
    let mut v = View {
        p: ui.painter().clone(),
        app,
        t: Theme::new(app.settings.light),
        scene: Scene::default(),
        tip: None,
        transform: TSTransform::IDENTITY,
    };
    if let Some(e) = &app.editor {
        v.editor(e);
    } else {
        v.pins();
        if let Some(panel) = app.panel {
            v.hub(panel)
        }
    }
    v.tooltip();
    v.notification();
    v.scene
}
