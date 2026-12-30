use crate::i18n::tr;
use ab_glyph::{Font, FontArc, FontVec};
use egui::{Context, FontData, FontDefinitions, FontFamily};
use std::{fs, sync::Arc};

/// Use the same installed CJK face for egui and the PNG renderer.
pub struct Fonts {
    pub latin: FontArc,
    pub cjk: Option<FontArc>,
}

#[cfg(target_os = "linux")]
fn system_face(pattern: &str) -> Option<FontData> {
    let output = std::process::Command::new("fc-match")
        .args(["-f", "%{file}\n%{index}\n", pattern])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let data = String::from_utf8(output.stdout).ok()?;
    let mut lines = data.lines();
    let bytes = fs::read(lines.next()?).ok()?;
    let index = lines.next()?.parse().ok()?;
    let mut face = FontData::from_owned(bytes);
    face.index = index;
    Some(face)
}

#[cfg(any(windows, target_os = "macos"))]
fn system_face(pattern: &str) -> Option<FontData> {
    let latin = pattern.starts_with("Noto Sans:");
    let heading = pattern.ends_with("Medium");
    #[cfg(windows)]
    let (dir, candidates): (_, &[&str]) = (
        std::path::PathBuf::from(std::env::var_os("SystemRoot")?).join("Fonts"),
        if latin {
            &["segoeuib.ttf", "arialbd.ttf"]
        } else if heading {
            &["msyhbd.ttc"]
        } else {
            &[
                "msyh.ttc",
                "msjh.ttc",
                "simhei.ttf",
                "simsun.ttc",
                "NotoSansCJK-Regular.ttc",
            ]
        },
    );
    #[cfg(target_os = "macos")]
    let (dir, candidates): (_, &[&str]) = (
        std::path::PathBuf::from("/System/Library/Fonts"),
        if latin {
            &["Supplemental/Arial Bold.ttf"]
        } else if heading {
            &["STHeiti Medium.ttc"]
        } else {
            &[
                "PingFang.ttc",
                "STHeiti Light.ttc",
                "Supplemental/Songti.ttc",
            ]
        },
    );
    for path in candidates {
        let Ok(bytes) = fs::read(dir.join(path)) else {
            continue;
        };
        let mut data = FontData::from_owned(bytes);
        // TTC collections on Windows and macOS can contain several scripts.
        for index in 0..32 {
            let Ok(face) = ab_glyph::FontRef::try_from_slice_and_index(data.bytes(), index) else {
                break;
            };
            if face.glyph_id(if latin { 'A' } else { '图' }).0 != 0 {
                data.index = index;
                return Some(data);
            }
        }
    }
    None
}

fn as_font(data: &FontData) -> Option<FontArc> {
    FontVec::try_from_vec_and_index(data.bytes().to_vec(), data.index)
        .ok()
        .map(FontArc::new)
}

pub fn cjk_face() -> Option<(FontData, FontArc)> {
    let system = ["Noto Sans CJK SC:lang=zh-cn", "sans-serif:lang=zh-cn"]
        .into_iter()
        .filter_map(system_face)
        .find_map(|data| {
            let font = as_font(&data)?;
            (font.glyph_id('图').0 != 0).then_some((data, font))
        });
    system.or_else(|| {
        let face = FontData::from_static(include_bytes!("../assets/zh-ui.otf"));
        let font = as_font(&face)?;
        Some((face, font))
    })
}

impl Fonts {
    pub fn load(ctx: &Context) -> Self {
        let mut defs = FontDefinitions::default();
        let latin = as_font(&defs.font_data["Ubuntu-Light"]).expect("bundled Latin font");
        let cjk = cjk_face();
        let cjk = cjk.map(|(face, font)| {
            defs.font_data.insert("zh".to_owned(), Arc::new(face));
            for family in [FontFamily::Proportional, FontFamily::Monospace] {
                defs.families.entry(family).or_default().push("zh".into());
            }
            font
        });
        if cjk.is_none() {
            eprintln!("SnapPin · {}", tr::missing_font());
        }
        let mut heading = defs.families[&FontFamily::Proportional].clone();
        for (name, pattern) in [
            ("zh-title", "Noto Sans CJK SC:style=Medium"),
            ("latin-title", "Noto Sans:style=Bold"),
        ] {
            if let Some(face) = system_face(pattern)
                && ab_glyph::FontRef::try_from_slice_and_index(face.bytes(), face.index).is_ok()
            {
                defs.font_data.insert(name.into(), Arc::new(face));
                heading.insert(0, name.into());
            }
        }
        defs.families
            .insert(FontFamily::Name("heading".into()), heading);
        ctx.set_fonts(defs);
        Self { latin, cjk }
    }
}

use ab_glyph::{ScaleFont, point};
use egui::{Pos2, Vec2, vec2};
use tiny_skia::Pixmap;

impl Fonts {
    fn face(&self, c: char) -> &FontArc {
        if self.latin.glyph_id(c).0 != 0 {
            return &self.latin;
        }
        self.cjk.as_ref().unwrap_or(&self.latin)
    }

    /// Keep the em width consistent when switching between CJK and Latin
    /// faces, whose typographic line-height metrics differ substantially.
    fn glyph(&self, c: char, em: f32) -> (&FontArc, ab_glyph::Glyph, f32) {
        let font = self.face(c);
        let scale = em * font.height_unscaled() / font.units_per_em().unwrap_or(1000.);
        let f = font.as_scaled(scale);
        let glyph = f.scaled_glyph(c);
        let advance = f.h_advance(glyph.id);
        (font, glyph, advance)
    }

    pub fn measure(&self, s: &str, em: f32) -> Vec2 {
        let mut max = 0f32;
        let mut rows = 0;
        for line in s.split('\n') {
            let w: f32 = line.chars().map(|c| self.glyph(c, em).2).sum();
            max = max.max(w);
            rows += 1;
        }
        vec2(max, rows as f32 * em * 1.38)
    }

    pub fn wrap(&self, text: &str, em: f32, max_width: f32) -> String {
        let mut result = String::new();
        let mut x = 0.;
        for c in text.chars() {
            if c == '\n' {
                x = 0.;
            } else {
                let advance = self.glyph(c, em).2;
                if x + advance > max_width && x > 0. {
                    result.push('\n');
                    x = 0.;
                }
                x += advance;
            }
            result.push(c);
        }
        result
    }

    pub fn draw(&self, canvas: &mut Pixmap, at: Pos2, s: &str, em: f32, color: [u8; 3]) {
        let (w, h) = (canvas.width() as i32, canvas.height() as i32);
        let mut pen = point(at.x, at.y + em);
        for c in s.chars() {
            if c == '\n' {
                pen.x = at.x;
                pen.y += em * 1.38;
                continue;
            }
            let (font, mut glyph, advance) = self.glyph(c, em);
            glyph.position = pen;
            pen.x += advance;
            if glyph.position.x > w as f32 + em || glyph.position.y < -em {
                continue;
            }
            if glyph.position.y > h as f32 + 2. * em {
                break;
            }
            let Some(outline) = font.outline_glyph(glyph) else {
                continue;
            };
            let origin = outline.px_bounds().min;
            outline.draw(|x, y, coverage| {
                let (x, y) = (origin.x as i32 + x as i32, origin.y as i32 + y as i32);
                if !(0..w).contains(&x) || !(0..h).contains(&y) {
                    return;
                }
                let offset = ((y * w + x) * 4) as usize;
                let dst = &mut canvas.data_mut()[offset..offset + 4];
                let a = (coverage.clamp(0., 1.) * 255.).round() as u32;
                for channel in 0..4 {
                    let src = if channel == 3 {
                        255
                    } else {
                        color[channel] as u32
                    };
                    dst[channel] = ((src * a + dst[channel] as u32 * (255 - a) + 127) / 255) as u8;
                }
            });
        }
    }
}

pub fn color_code(value: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", value[0], value[1], value[2])
}

pub fn parse_color(s: &str) -> Option<[u8; 3]> {
    let s = s.trim();
    if let Some(hex) = s.strip_prefix('#') {
        if !hex.is_ascii() {
            return None;
        }
        let hex = match hex.len() {
            6 => hex.to_owned(),
            3 => hex.chars().flat_map(|c| [c, c]).collect(),
            _ => return None,
        };
        let channel = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
        return Some([channel(0)?, channel(2)?, channel(4)?]);
    }
    let values = s
        .strip_prefix("rgb(")?
        .strip_suffix(')')?
        .split(',')
        .map(|v| v.trim().parse::<u8>())
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    values.try_into().ok()
}

pub fn into_rgba(canvas: Pixmap) -> image::RgbaImage {
    image::RgbaImage::from_raw(canvas.width(), canvas.height(), canvas.take_demultiplied())
        .expect("pixmap contains exactly width × height pixels")
}

impl Fonts {
    pub fn note(&self, text: &str) -> anyhow::Result<image::RgbaImage> {
        let text = text.trim().replace('\t', "    ").replace("\r\n", "\n");
        anyhow::ensure!(!text.is_empty(), tr::empty_clipboard());
        anyhow::ensure!(text.chars().count() <= 8192, tr::text_limit());
        if let Some(rgb) = parse_color(&text) {
            let mut pm = Pixmap::new(384, 232).unwrap();
            pm.fill(tiny_skia::Color::from_rgba8(rgb[0], rgb[1], rgb[2], 255));
            let [r, g, b] = rgb.map(u32::from);
            let ink = if 299 * r + 587 * g + 114 * b > 150000 {
                [24, 29, 40]
            } else {
                [255; 3]
            };
            self.draw(&mut pm, egui::pos2(26., 117.), &color_code(rgb), 38., ink);
            self.draw(
                &mut pm,
                egui::pos2(28., 169.),
                &format!("RGB   {r}   {g}   {b}"),
                21.,
                ink,
            );
            return Ok(into_rgba(pm));
        }
        let wrapped = self.wrap(&text, 26., 820.);
        let size = self.measure(&wrapped, 26.);
        anyhow::ensure!(size.y <= 5400., tr::too_many_lines());
        let mut pm = Pixmap::new(
            size.x.ceil().max(52.) as u32 + 60,
            size.y.ceil() as u32 + 46,
        )
        .ok_or_else(|| anyhow::anyhow!(tr::note_failed()))?;
        pm.fill(tiny_skia::Color::from_rgba8(255, 249, 220, 255));
        self.draw(&mut pm, egui::pos2(30., 23.), &wrapped, 26., [47, 45, 40]);
        Ok(into_rgba(pm))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bundled_font_covers_chinese_ui_on_every_platform() {
        let font =
            ab_glyph::FontRef::try_from_slice(include_bytes!("../assets/zh-ui.otf")).unwrap();
        let source = concat!(include_str!("i18n.rs"), include_str!("i18n/tr.rs"));
        for c in source.chars().filter(|c| {
            matches!(
                c,
                '\u{4e00}'..='\u{9fff}' | '。' | '，' | '、' | '（' | '）' | '「' | '」'
            )
        }) {
            assert_ne!(font.glyph_id(c).0, 0, "Missing UI glyph {c}");
        }
    }

    #[test]
    fn accepts_only_valid_colors() {
        assert_eq!(parse_color("#FA3"), Some([255, 170, 51]));
        assert_eq!(parse_color("rgb(0, 9,255)"), Some([0, 9, 255]));
        assert_eq!(parse_color("#中文字"), None);
        assert_eq!(parse_color("RGB(256,0,-1)"), None);
        assert_eq!(parse_color("abc"), None);
        assert_eq!(color_code([160, 1, 15]), "#A0010F");
    }
}
