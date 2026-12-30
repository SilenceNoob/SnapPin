//! Software presentation for native alpha windows. The editor and exports
//! still work on the original RGBA frames. Only egui's display meshes are
//! rasterized here, into sRGB pixels with premultiplied alpha.
use crate::{app::Scene, desktop::Screen};
use egui::{
    ClippedPrimitive, Color32 as Color, ColorImage, Pos2, Rect, TextureFilter, TextureId,
    TexturesDelta,
    epaint::{ImageData, Primitive, Vertex},
};
use std::{collections::HashMap, sync::Arc};

#[derive(Default)]
pub struct Renderer {
    textures: HashMap<TextureId, Texture>,
}

struct Texture {
    image: Arc<ColorImage>,
    nearest: bool,
    mips: Vec<ColorImage>,
}

/// One tightly bounded window per input rectangle, plus a mouse-transparent
/// window for shadows, click-through pins and transient notifications.
pub struct Layer {
    pub screen: Screen,
    pub interactive: bool,
    pub pixels: Vec<Color>,
}

fn pixel_bounds(screen: Screen, rect: Rect) -> Option<Rect> {
    let hit = rect.intersect(screen.rect);
    if !hit.is_positive() {
        return None;
    }
    let edge = |point| screen.to_pixel(point).round().to_pos2();
    let area = Rect::from_min_max(edge(hit.min), edge(hit.max));
    area.is_positive().then_some(area)
}

fn subscreen(screen: Screen, bounds: Rect) -> Screen {
    let point = |pos: Pos2| screen.rect.min + pos.to_vec2() / screen.scale();
    Screen {
        id: screen.id,
        rect: Rect::from_min_max(point(bounds.min), point(bounds.max)),
        pixels: [bounds.width() as u32, bounds.height() as u32],
    }
}

impl Renderer {
    pub fn update(&mut self, delta: &mut TexturesDelta) {
        for (id, changes) in delta.set.drain() {
            for change in changes {
                let ImageData::Color(image) = &change.image;
                if let Some([x, y]) = change.pos {
                    let tex = self
                        .textures
                        .get_mut(&id)
                        .expect("egui texture before patch");
                    let target = Arc::make_mut(&mut tex.image);
                    let stride = target.width();
                    for (i, row) in image.pixels().chunks_exact(image.width()).enumerate() {
                        let pos = (y + i) * stride + x;
                        target.pixels_mut()[pos..pos + row.len()].copy_from_slice(row);
                    }
                    tex.mips.clear();
                } else {
                    let mut mips = Vec::new();
                    if change.options.mipmap_mode.is_some() {
                        let mut level = image.as_ref();
                        while level.width().min(level.height()) >= 32 {
                            let [w, h] = level.resolution().map(|v| v / 2);
                            let mut pixels = Vec::with_capacity(w * h);
                            for y in 0..h {
                                for x in 0..w {
                                    let idx = 2 * (x + y * level.width());
                                    let pair = |p: usize| {
                                        level.pixels()[p].lerp_to_gamma(level.pixels()[p + 1], 0.5)
                                    };
                                    pixels.push(
                                        pair(idx).lerp_to_gamma(pair(idx + level.width()), 0.5),
                                    );
                                }
                            }
                            mips.push(ColorImage::new([w, h], pixels));
                            level = mips.last().unwrap();
                        }
                    }
                    self.textures.insert(
                        id,
                        Texture {
                            image: image.clone(),
                            nearest: change.options.magnification == TextureFilter::Nearest,
                            mips,
                        },
                    );
                }
            }
        }
    }

    pub fn free(&mut self, delta: &mut TexturesDelta) {
        for id in delta.free.drain() {
            self.textures.remove(&id);
        }
    }

    pub fn layers(&self, screen: Screen, scene: &Scene, jobs: &[ClippedPrimitive]) -> Vec<Layer> {
        let mut extent = Rect::NOTHING;
        for &r in &scene.visible {
            if let Some(area) = pixel_bounds(screen, r) {
                extent = extent.union(area);
            }
        }
        if !extent.is_positive() {
            return vec![];
        }
        let mut input: Vec<Rect> = Vec::new();
        for &r in &scene.input {
            if let Some(area) = pixel_bounds(screen, r)
                && !input.iter().any(|v| v.contains_rect(area))
            {
                input.retain(|v| !area.contains_rect(*v));
                input.push(area);
                extent = extent.union(area);
            }
        }
        let target = subscreen(screen, extent);
        let stride = target.pixels[0] as usize;
        let mut layer = Layer {
            screen: target,
            interactive: input.as_slice() == [extent],
            pixels: vec![Color::TRANSPARENT; stride * target.pixels[1] as usize],
        };
        for job in jobs {
            let Some(clip) = pixel_bounds(target, job.clip_rect) else {
                continue;
            };
            match &job.primitive {
                Primitive::Mesh(mesh) => {
                    let Some(texture) = self.textures.get(&mesh.texture_id) else {
                        continue;
                    };
                    for tri in mesh.indices.chunks_exact(3) {
                        let vertex = |i: u32| {
                            let mut v = mesh.vertices[i as usize];
                            v.pos = target.to_pixel(v.pos).to_pos2();
                            v
                        };
                        triangle(
                            &mut layer.pixels,
                            stride,
                            clip,
                            texture,
                            [vertex(tri[0]), vertex(tri[1]), vertex(tri[2])],
                        );
                    }
                }
                Primitive::Clear(rect) => {
                    if let Some(r) = pixel_bounds(target, *rect) {
                        let r = r.intersect(clip);
                        if r.is_positive() {
                            for y in r.top() as usize..r.bottom() as usize {
                                layer.pixels[y * stride + r.left() as usize
                                    ..y * stride + r.right() as usize]
                                    .fill(Color::TRANSPARENT);
                            }
                        }
                    }
                }
                Primitive::Callback(_) => debug_assert!(false, "unexpected egui paint callback"),
            }
        }
        if layer.interactive || input.is_empty() {
            return vec![layer];
        }
        // Split after compositing, so overlapping translucent images, menus
        // and shadows are blended exactly once. No cursor polling is needed.
        let mut layers = Vec::with_capacity(input.len() + 1);
        for r in input {
            let region = subscreen(screen, r);
            let [w, h] = region.pixels.map(|v| v as usize);
            let offset = r.min - extent.min;
            let mut pixels = Vec::with_capacity(w * h);
            for row in 0..h {
                let i = (offset.y as usize + row) * stride + offset.x as usize;
                let part = &mut layer.pixels[i..i + w];
                pixels.extend_from_slice(part);
                part.fill(Color::TRANSPARENT);
            }
            layers.push(Layer {
                screen: region,
                interactive: true,
                pixels,
            });
        }
        if layer.pixels.iter().any(|p| p.a() > 0) {
            layers.push(layer);
        }
        layers
    }
}

fn sample(image: &ColorImage, uv: Pos2, nearest: bool) -> Color {
    let [w, h] = image.resolution();
    let (x, y) = (uv.x * w as f32, uv.y * h as f32);
    if nearest {
        return image.pixels()[(y as usize).min(h - 1) * w + (x as usize).min(w - 1)];
    }
    let (x, y) = (
        (x - 0.5).clamp(0., (w - 1) as f32),
        (y - 0.5).clamp(0., (h - 1) as f32),
    );
    let (x0, y0) = (x as usize, y as usize);
    let row = |v: usize| {
        let line = &image.pixels()[v * w..(v + 1) * w];
        line[x0].lerp_to_gamma(line[(x0 + 1).min(w - 1)], x - x0 as f32)
    };
    row(y0).lerp_to_gamma(row((y0 + 1).min(h - 1)), y - y0 as f32)
}

// Sample at pixel centers and use half-open spans. A triangle pair sharing
// an edge therefore cannot leave a gap or double-blend translucent pixels.
fn triangle(out: &mut [Color], stride: usize, clip: Rect, texture: &Texture, mut v: [Vertex; 3]) {
    v.sort_unstable_by(|a, b| a.pos.y.total_cmp(&b.pos.y));
    let [a, b, c] = v;
    let edge = |coord: f32| (coord - 0.5).ceil().max(0.) as usize;
    let y0 = edge(a.pos.y.max(clip.top()));
    let y1 = edge(c.pos.y.min(clip.bottom()));
    if y0 >= y1 {
        return;
    }
    let at_y = |p: Vertex, q: Vertex, y: f32| {
        let f = (y - p.pos.y) / (q.pos.y - p.pos.y);
        Vertex {
            pos: p.pos + (q.pos - p.pos) * f,
            uv: p.uv + (q.uv - p.uv) * f,
            color: p.color.lerp_to_gamma(q.color, f),
        }
    };
    let solid = a.uv == b.uv && a.uv == c.uv;
    let uniform = a.color == b.color && a.color == c.color;
    let texel = if solid {
        sample(&texture.image, a.uv, true)
    } else {
        Color::WHITE
    };
    let image = texture
        .mips
        .iter()
        .rev()
        .find(|im| im.height() as f32 >= c.pos.y - a.pos.y - 0.01)
        .unwrap_or(&texture.image);
    for y in y0..y1 {
        let fy = y as f32 + 0.5;
        let mut left = at_y(a, c, fy);
        let mut right = if fy < b.pos.y {
            at_y(a, b, fy)
        } else {
            at_y(b, c, fy)
        };
        if left.pos.x > right.pos.x {
            std::mem::swap(&mut left, &mut right);
        }
        let x0 = edge(left.pos.x.max(clip.left()));
        let x1 = edge(right.pos.x.min(clip.right()));
        if x0 >= x1 {
            continue;
        }
        let row = &mut out[y * stride + x0..y * stride + x1];
        if solid && uniform {
            let color = texel * a.color;
            if color.a() == 255 {
                row.fill(color)
            } else {
                for p in row {
                    *p = p.blend(color);
                }
            }
            continue;
        }
        let width = right.pos.x - left.pos.x;
        let offset = x0 as f32 + 0.5 - left.pos.x;
        let duv = (right.uv - left.uv) / width;
        let start = left.uv + duv * offset;
        // Exact-size screenshots and 100% pins copy whole rows. Avoid a
        // sampler (and float round-off) in this common high-resolution path.
        if !solid
            && uniform
            && a.color == Color::WHITE
            && (duv.x * image.width() as f32 - 1.).abs() < 0.001
            && duv.y.abs() < 1e-7
        {
            let u = start.x * image.width() as f32;
            let v = start.y * image.height() as f32;
            if (u.fract() - 0.5).abs() < 0.005
                && (v.fract() - 0.5).abs() < 0.005
                && (u as usize) + row.len() <= image.width()
                && (v as usize) < image.height()
            {
                let first = (v as usize) * image.width() + (u as usize);
                let source = &image.pixels()[first..first + row.len()];
                if source.iter().all(|p| p.a() == 255) {
                    row.copy_from_slice(source);
                } else {
                    for (p, &color) in row.iter_mut().zip(source) {
                        *p = p.blend(color);
                    }
                }
                continue;
            }
        }
        for (i, p) in row.iter_mut().enumerate() {
            let tint = if uniform {
                a.color
            } else {
                left.color
                    .lerp_to_gamma(right.color, (i as f32 + offset) / width)
            };
            let color = if solid {
                texel
            } else {
                sample(image, start + duv * i as f32, texture.nearest)
            };
            *p = p.blend(color * tint);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{
        TextureOptions,
        epaint::{ImageDelta, Mesh},
        pos2, vec2,
    };

    fn output() -> Screen {
        Screen {
            id: 1,
            rect: Rect::from_min_size(pos2(-5., -2.), vec2(10., 5.)),
            pixels: [20, 10],
        }
    }

    #[test]
    fn raster_matches_original_pixels_without_triangle_seams() {
        let screen = output();
        let pixels = (0..200)
            .map(|i| Color::from_rgba_unmultiplied(7, i, 210, 155))
            .collect::<Vec<_>>();
        let id = TextureId::Managed(13);
        let mut delta = TexturesDelta::default();
        delta.set.entry(id).or_default().push(ImageDelta::full(
            ColorImage::new([20, 10], pixels.clone()),
            TextureOptions::NEAREST,
        ));
        let mut renderer = Renderer::default();
        renderer.update(&mut delta);
        let mut mesh = Mesh::with_texture(id);
        mesh.add_rect_with_uv(screen.rect, crate::picture::uv(), Color::WHITE);
        let mut jobs = [ClippedPrimitive {
            primitive: Primitive::Mesh(mesh),
            clip_rect: screen.rect,
        }];
        let mut scene = Scene::default();
        scene.visible.push(screen.rect);
        scene.input.push(screen.rect);
        let layers = renderer.layers(screen, &scene, &jobs);
        assert_eq!(layers.len(), 1);
        assert!(layers[0].interactive);
        assert_eq!(layers[0].screen, screen);
        assert_eq!(layers[0].pixels, pixels);
        jobs[0].clip_rect = screen.rect.shrink(1.);
        let clipped = renderer.layers(screen, &scene, &jobs);
        assert_eq!(clipped[0].pixels[41], Color::TRANSPARENT);
        assert_eq!(clipped[0].pixels[42], pixels[42]);
        delta.free.insert(id);
        renderer.free(&mut delta);
        assert!(renderer.textures.is_empty());
    }

    #[test]
    fn overlapping_input_regions_preserve_the_visual_composite() {
        let screen = output();
        let mut scene = Scene::default();
        scene.visible.push(screen.rect);
        scene.input.push(screen.rect.shrink(1.0));
        scene.input.push(screen.rect.shrink(1.5));
        scene
            .input
            .push(Rect::from_min_size(pos2(-1., 0.), vec2(5., 3.)));
        let mut renderer = Renderer::default();
        let ctx = egui::Context::default();
        let mut raw = egui::RawInput {
            screen_rect: Some(screen.rect),
            ..Default::default()
        };
        raw.viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .native_pixels_per_point = Some(2.);
        let color = Color::from_black_alpha(110);
        let mut output = ctx.run_ui(raw, |ui| {
            ui.painter().rect_filled(screen.rect, 0, color);
        });
        renderer.update(&mut output.textures_delta);
        let jobs = ctx.tessellate(output.shapes, output.pixels_per_point);
        let layers = renderer.layers(screen, &scene, &jobs);
        assert_eq!(layers.iter().filter(|l| l.interactive).count(), 2);
        assert_eq!(layers.iter().filter(|l| !l.interactive).count(), 1);
        let mut reconstructed = [Color::TRANSPARENT; 200];
        for layer in layers {
            let [w, h] = layer.screen.pixels.map(|x| x as usize);
            let at = screen.to_pixel(layer.screen.rect.min);
            for y in 0..h {
                for x in 0..w {
                    let i = (at.y as usize + y) * 20 + at.x as usize + x;
                    reconstructed[i] = reconstructed[i].blend(layer.pixels[y * w + x]);
                }
            }
        }
        assert_eq!(reconstructed, [color; 200]);
    }
}
