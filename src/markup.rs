//! Non-destructive operations are kept in desktop coordinates. Export and
//! the settled editor preview use this exact same renderer.
use crate::fonts::{Fonts, into_rgba};
use crate::i18n::tr;
use egui::{Pos2, Rect, Vec2, pos2, vec2};
use image::{RgbaImage, imageops};
use tiny_skia::{
    FillRule, IntSize, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform,
};

pub const COLORS: [[u8; 3]; 8] = [
    [255, 74, 91],
    [255, 156, 59],
    [255, 215, 71],
    [44, 215, 158],
    [54, 153, 255],
    [158, 117, 255],
    [255, 255, 255],
    [20, 25, 35],
];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tool {
    #[default]
    Select,
    Box,
    Oval,
    Line,
    Arrow,
    Pen,
    Marker,
    Text,
    Number,
    Mosaic,
    Blur,
    Cover,
    Erase,
}

impl Tool {
    pub const ORDER: [Tool; 13] = [
        Self::Select,
        Self::Box,
        Self::Oval,
        Self::Line,
        Self::Arrow,
        Self::Pen,
        Self::Marker,
        Self::Text,
        Self::Number,
        Self::Mosaic,
        Self::Blur,
        Self::Cover,
        Self::Erase,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Select => tr::tool_select(),
            Self::Box => tr::tool_rect(),
            Self::Oval => tr::tool_oval(),
            Self::Line => tr::tool_line(),
            Self::Arrow => tr::tool_arrow(),
            Self::Pen => tr::tool_pen(),
            Self::Marker => tr::tool_highlight(),
            Self::Text => tr::tool_text(),
            Self::Number => tr::tool_number(),
            Self::Mosaic => tr::tool_mosaic(),
            Self::Blur => tr::tool_blur(),
            Self::Cover => tr::tool_cover(),
            Self::Erase => tr::tool_erase(),
        }
    }
    pub fn can_color(self) -> bool {
        !matches!(self, Self::Select | Self::Erase | Self::Mosaic | Self::Blur)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub rgb: [u8; 3],
    pub width: f32,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            rgb: COLORS[0],
            width: 3.,
        }
    }
}

impl Style {
    pub fn font_size(self) -> f32 {
        14. + self.width * 2.5
    }
    pub fn badge_radius(self) -> f32 {
        10. + self.width
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub tool: Tool,
    pub style: Style,
    pub points: Vec<Pos2>,
    pub text: String,
}

impl Mark {
    pub fn new(tool: Tool, style: Style, at: Pos2) -> Self {
        Self {
            tool,
            style,
            points: vec![at],
            text: String::new(),
        }
    }

    pub fn extend(&mut self, mut at: Pos2, constrain: bool) {
        if matches!(self.tool, Tool::Pen | Tool::Marker) {
            if self.end().distance(at) > 0.5 && self.points.len() < 65536 {
                self.points.push(at)
            }
            return;
        }
        if constrain {
            let d = at - self.start();
            if matches!(self.tool, Tool::Box | Tool::Oval) {
                at = self.start() + vec2(d.x.signum(), d.y.signum()) * d.x.abs().max(d.y.abs());
            } else if matches!(self.tool, Tool::Line | Tool::Arrow) {
                let step = std::f32::consts::FRAC_PI_4;
                at = self.start() + Vec2::angled((d.angle() / step).round() * step) * d.length();
            }
        }
        self.points.truncate(1);
        self.points.push(at)
    }

    pub fn start(&self) -> Pos2 {
        self.points[0]
    }
    pub fn end(&self) -> Pos2 {
        *self.points.last().unwrap()
    }

    pub fn bounds(&self, fonts: &Fonts) -> Rect {
        match self.tool {
            Tool::Text => Rect::from_min_size(
                self.start(),
                fonts.measure(&self.text, self.style.font_size()),
            ),
            Tool::Number => {
                Rect::from_center_size(self.start(), Vec2::splat(self.style.badge_radius() * 2.))
            }
            _ => Rect::from_points(&self.points).expand(self.style.width * 2.),
        }
    }

    pub fn hit(&self, p: Pos2, fonts: &Fonts) -> bool {
        if !self.bounds(fonts).expand(4.).contains(p) {
            return false;
        }
        let tol = 4. + self.style.width;
        match self.tool {
            Tool::Box => {
                let r = Rect::from_two_pos(self.start(), self.end());
                !r.shrink(tol).contains(p)
            }
            Tool::Oval => {
                let r = Rect::from_two_pos(self.start(), self.end());
                let half = (r.size() / 2.).max(Vec2::splat(0.1));
                (((p - r.center()) / half).length() - 1.).abs() * half.min_elem() < tol
            }
            Tool::Line | Tool::Arrow | Tool::Pen | Tool::Marker => {
                self.points.windows(2).any(|line| {
                    let delta = line[1] - line[0];
                    let t = ((p - line[0]).dot(delta) / delta.length_sq().max(0.01)).clamp(0., 1.);
                    (line[0] + delta * t).distance(p)
                        < tol * if self.tool == Tool::Marker { 2. } else { 1. }
                }) || self.start().distance(p) < tol
            }
            _ => true,
        }
    }
}

pub fn arrow_head(a: Pos2, b: Pos2, width: f32) -> [Pos2; 3] {
    let back = (a - b).normalized() * (width * 3.6 + 6.).min(a.distance(b) * 0.72);
    let side = back.rot90() * 0.43;
    [b + back + side, b, b + back - side]
}

fn sk_rect(r: Rect) -> Option<tiny_skia::Rect> {
    tiny_skia::Rect::from_ltrb(r.left(), r.top(), r.right(), r.bottom())
}

pub fn render(mut img: RgbaImage, view: Rect, marks: &[Mark], fonts: &Fonts) -> RgbaImage {
    if marks.is_empty() {
        return img;
    }
    let scale = vec2(img.width() as f32, img.height() as f32) / view.size();
    let unit = scale.x.min(scale.y);
    let project = |p: Pos2| ((p - view.min) * scale).to_pos2();
    let size = IntSize::from_wh(img.width(), img.height()).unwrap();
    // Premultiplication is lossy at low alpha. Keep straight-alpha values
    // for untouched translucent pixels without duplicating opaque captures.
    let original = img
        .pixels()
        .any(|p| p[3] != 255 && p.0 != [0; 4])
        .then(|| img.clone());
    if original.is_some() {
        for p in img.pixels_mut() {
            let [r, g, b, a] = p.0;
            let c = tiny_skia::ColorU8::from_rgba(r, g, b, a).premultiply();
            p.0 = [c.red(), c.green(), c.blue(), a];
        }
    }
    let mut pm = Pixmap::from_vec(img.into_raw(), size).unwrap();
    for m in marks {
        let (a, b) = (project(m.start()), project(m.end()));
        let r = Rect::from_two_pos(a, b);
        let w = (m.style.width * unit).max(1.);
        let [red, g, b_ch] = m.style.rgb;
        let mut paint = Paint::default();
        paint.set_color_rgba8(red, g, b_ch, if m.tool == Tool::Marker { 96 } else { 255 });
        let stroke = Stroke {
            width: if m.tool == Tool::Marker { w * 5. } else { w },
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        };
        let mut path = PathBuilder::new();
        match m.tool {
            Tool::Box | Tool::Oval | Tool::Cover => {
                if m.tool == Tool::Cover {
                    let r = Rect::from_min_max(
                        pos2(r.min.x.floor(), r.min.y.floor()),
                        pos2(r.max.x.ceil(), r.max.y.ceil()),
                    );
                    if let Some(rect) = sk_rect(r) {
                        paint.anti_alias = false;
                        pm.fill_rect(rect, &paint, Transform::identity(), None);
                    }
                    continue;
                }
                if let Some(rect) = sk_rect(r) {
                    if m.tool == Tool::Box {
                        path.push_rect(rect)
                    } else {
                        path.push_oval(rect)
                    }
                }
            }
            Tool::Pen | Tool::Marker | Tool::Line | Tool::Arrow => {
                path.move_to(a.x, a.y);
                if m.points.len() == 1 {
                    path.push_circle(a.x, a.y, stroke.width * 0.5);
                } else {
                    for p in m.points.iter().skip(1) {
                        let p = project(*p);
                        path.line_to(p.x, p.y);
                    }
                    if m.tool == Tool::Arrow {
                        let [c, _, d] = arrow_head(a, b, w);
                        path.move_to(c.x, c.y);
                        path.line_to(b.x, b.y);
                        path.line_to(d.x, d.y);
                    }
                }
            }
            Tool::Mosaic | Tool::Blur => {
                filter(&mut pm, r, w, m.tool == Tool::Blur);
                continue;
            }
            Tool::Text => {
                let size = m.style.font_size() * unit;
                let shadow = if red as u16 + g as u16 + b_ch as u16 > 360 {
                    [25, 28, 34]
                } else {
                    [248, 248, 248]
                };
                fonts.draw(&mut pm, a + vec2(unit, unit), &m.text, size, shadow);
                fonts.draw(&mut pm, a, &m.text, size, m.style.rgb);
                continue;
            }
            Tool::Number => {
                let radius = m.style.badge_radius() * unit;
                if let Some(circle) = PathBuilder::from_circle(a.x, a.y, radius) {
                    pm.fill_path(
                        &circle,
                        &paint,
                        FillRule::Winding,
                        Transform::identity(),
                        None,
                    );
                }
                let em = radius * if m.text.len() < 3 { 1.2 } else { 0.86 };
                let offset = vec2(fonts.measure(&m.text, em).x / 2., em * 0.64);
                let ink = if u16::from(red) + u16::from(g) * 2 + u16::from(b_ch) > 650 {
                    [20, 25, 35]
                } else {
                    [255; 3]
                };
                fonts.draw(&mut pm, a - offset, &m.text, em, ink);
                continue;
            }
            Tool::Select | Tool::Erase => continue,
        }
        if let Some(line) = path.finish() {
            if m.points.len() == 1 {
                pm.fill_path(
                    &line,
                    &paint,
                    FillRule::Winding,
                    Transform::identity(),
                    None,
                )
            } else {
                pm.stroke_path(&line, &paint, &stroke, Transform::identity(), None);
            }
        }
    }
    let Some(mut output) = original else {
        return into_rgba(pm);
    };
    for (p, c) in output.pixels_mut().zip(pm.pixels()) {
        let [r, g, b, a] = p.0;
        if a != 255 && tiny_skia::ColorU8::from_rgba(r, g, b, a).premultiply() == *c {
            continue;
        }
        let c = c.demultiply();
        p.0 = [c.red(), c.green(), c.blue(), c.alpha()];
    }
    output
}

fn filter(pm: &mut Pixmap, rect: Rect, width: f32, blur: bool) {
    let r = rect.intersect(Rect::from_min_size(
        Pos2::ZERO,
        vec2(pm.width() as f32, pm.height() as f32),
    ));
    if !r.is_positive() {
        return;
    }
    let (x, y, w, h) = (
        r.min.x.floor() as u32,
        r.min.y.floor() as u32,
        (r.max.x.ceil() - r.min.x.floor()) as u32,
        (r.max.y.ceil() - r.min.y.floor()) as u32,
    );
    let stride = pm.width() as usize * 4;
    let mut piece = RgbaImage::new(w, h);
    let range = |row: usize| {
        let start = (row + y as usize) * stride + x as usize * 4;
        start..start + w as usize * 4
    };
    for (i, row) in piece.as_mut().chunks_exact_mut(w as usize * 4).enumerate() {
        row.copy_from_slice(&pm.data()[range(i)]);
    }
    if blur {
        piece = imageops::fast_blur(&piece, (width * 2.4).clamp(2., 54.));
    } else {
        let block = (width * 3.6).round() as u32;
        for top in (0..h).step_by(block.max(2) as usize) {
            for left in (0..w).step_by(block.max(2) as usize) {
                let bottom = (top + block).min(h);
                let right = (left + block).min(w);
                let mut sums = [0u64; 4];
                for j in top..bottom {
                    for i in left..right {
                        for (sum, channel) in sums.iter_mut().zip(piece.get_pixel(i, j).0) {
                            *sum += u64::from(channel);
                        }
                    }
                }
                let count = u64::from((bottom - top) * (right - left));
                let color = image::Rgba(sums.map(|v| (v / count) as u8));
                for j in top..bottom {
                    for i in left..right {
                        piece.put_pixel(i, j, color);
                    }
                }
            }
        }
    }
    for (i, row) in piece.as_raw().chunks_exact(w as usize * 4).enumerate() {
        pm.data_mut()[range(i)].copy_from_slice(row);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;
    #[test]
    fn translucent_pixels_outside_marks_stay_byte_exact() {
        let fonts = Fonts::load(&egui::Context::default());
        let image = RgbaImage::from_fn(24, 24, |x, y| {
            Rgba([117, 210, 43, ((x + 3 * y) % 13) as u8])
        });
        let view = Rect::from_min_size(Pos2::ZERO, Vec2::splat(24.));
        let mut cover = Mark::new(Tool::Cover, Style::default(), pos2(4., 5.));
        cover.extend(pos2(7., 9.), false);
        let output = render(image.clone(), view, &[cover], &fonts);
        for (x, y, p) in output.enumerate_pixels() {
            if (4..7).contains(&x) && (5..9).contains(&y) {
                assert_eq!(p.0, [255, 74, 91, 255]);
            } else {
                assert_eq!(p, image.get_pixel(x, y));
            }
        }
    }
    #[test]
    fn conceal_and_mosaic_are_baked_into_output() {
        let fonts = Fonts::load(&egui::Context::default());
        let mut img = RgbaImage::new(80, 60);
        for (x, y, p) in img.enumerate_pixels_mut() {
            *p = Rgba([x as u8, y as u8, 0, 255]);
        }
        let view = Rect::from_min_size(pos2(-20., 40.), vec2(40., 30.));
        let mut cover = Mark::new(Tool::Cover, Style::default(), pos2(-15., 46.));
        cover.extend(pos2(-4., 52.), false);
        let mut mosaic = Mark::new(Tool::Mosaic, Style::default(), pos2(15., 60.));
        mosaic.extend(pos2(5., 51.), false);
        let result = render(img.clone(), view, &[cover, mosaic], &fonts);
        assert_eq!(result.get_pixel(9, 12), img.get_pixel(9, 12));
        assert_eq!(result.get_pixel(10, 12).0, [255, 74, 91, 255]);
        assert_eq!(result.get_pixel(31, 23).0, [255, 74, 91, 255]);
        assert_eq!(result.get_pixel(32, 24), img.get_pixel(32, 24));
        assert_eq!(result.get_pixel(52, 25), result.get_pixel(54, 29));
        assert_ne!(result.get_pixel(52, 25), img.get_pixel(52, 25));
    }

    #[test]
    fn lock_angle_and_square() {
        let mut m = Mark::new(Tool::Arrow, Style::default(), pos2(10., 20.));
        m.extend(pos2(21., 32.), true);
        let d = m.end() - m.start();
        assert!((d.x - d.y).abs() < 0.001);
        m.tool = Tool::Box;
        m.extend(pos2(4., 41.), true);
        assert_eq!(m.end(), pos2(-11., 41.));
    }
}
