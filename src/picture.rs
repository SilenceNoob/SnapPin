use crate::storage::Pixels;
use egui::{ColorImage, Context, Rect, TextureHandle, TextureOptions, Vec2, pos2, vec2};
use image::imageops;

pub fn texture(ctx: &Context, image: &Pixels, options: TextureOptions) -> TextureHandle {
    let max = ctx.input(|i| i.max_texture_side) as u32;
    let (w, h) = image.dimensions();
    let reduced;
    let raw = if w.max(h) > max {
        let ratio = max as f64 / f64::from(w.max(h));
        reduced = imageops::resize(
            image.as_ref(),
            (w as f64 * ratio).round().max(1.) as u32,
            (h as f64 * ratio).round().max(1.) as u32,
            imageops::FilterType::Triangle,
        );
        &reduced
    } else {
        image.as_ref()
    };
    let data = ColorImage::from_rgba_unmultiplied(
        [raw.width() as usize, raw.height() as usize],
        raw.as_raw(),
    );
    ctx.load_texture("image", data, options)
}

pub fn display_size(image: &Pixels) -> Vec2 {
    vec2(image.width() as f32, image.height() as f32)
}

pub fn fit(size: Vec2, box_size: Vec2) -> Vec2 {
    size * (box_size / size).min_elem()
}

pub fn uv() -> Rect {
    Rect::from_min_max(pos2(0., 0.), pos2(1., 1.))
}
