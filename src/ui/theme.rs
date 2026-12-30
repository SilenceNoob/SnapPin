//! Interface colors stay achromatic. Only warnings and destructive actions
//! use a hue. Captured pixels, color samples and annotation inks are content.
use egui::Color32 as C;

#[derive(Clone, Copy)]
pub(super) struct Theme {
    pub light: bool,
    pub bg: C,
    pub sub: C,
    pub inset: C,
    pub hover: C,
    pub border: C,
    pub divider: C,
    pub text: C,
    pub muted: C,
    pub icon: C,
    pub disabled: C,
    pub primary: C,
    pub on_primary: C,
    pub selected: C,
    pub danger: C,
    pub switch_off: C,
    pub artwork: C,
}

impl Theme {
    pub fn new(light: bool) -> Self {
        // Each row is one semantic pair, light followed by dark.
        let gray = |day, night| C::from_gray(if light { day } else { night });
        Self {
            light,
            bg: gray(252, 25),
            sub: gray(244, 36),
            inset: gray(248, 21),
            hover: gray(232, 54),
            border: gray(215, 66),
            divider: gray(230, 49),
            text: gray(24, 244),
            muted: gray(97, 178),
            icon: gray(75, 200),
            disabled: gray(155, 108),
            primary: gray(31, 235),
            on_primary: gray(255, 23),
            selected: gray(221, 68),
            switch_off: gray(137, 115),
            artwork: gray(206, 255),
            danger: if light {
                C::from_rgb(174, 38, 52)
            } else {
                C::from_rgb(255, 128, 132)
            },
        }
    }

    pub fn tile(self, over: bool, pressed: bool) -> (C, C) {
        let (start, end) = if self.light { (253, 233) } else { (49, 34) };
        let lift = if pressed {
            -5
        } else if over {
            6
        } else {
            0
        };
        let tone = |v: i16| C::from_gray((v + lift).clamp(0, 255) as u8);
        (tone(start), tone(end))
    }

    pub fn action(self, over: bool) -> (C, C) {
        let fill = if !over {
            self.primary
        } else if self.light {
            C::BLACK
        } else {
            C::WHITE
        };
        (fill, self.on_primary)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contrast(a: C, b: C) -> f32 {
        let luminance = |c: C| {
            let [r, g, b, _] = egui::Rgba::from(c).to_array();
            0.2126 * r + 0.7152 * g + 0.0722 * b
        };
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn both_themes_preserve_text_icon_and_switch_contrast() {
        for light in [true, false] {
            let t = Theme::new(light);
            for bg in [t.bg, t.sub, t.inset, t.hover, t.selected] {
                for color in [t.text, t.muted, t.icon] {
                    assert!(contrast(color, bg) >= 4.5, "{color:?} on {bg:?}");
                }
            }
            for over in [true, false] {
                let (fill, label) = t.action(over);
                assert!(contrast(fill, label) >= 7.);
                assert!(contrast(fill, t.bg) >= 7.);
                for pressed in [true, false] {
                    let (start, end) = t.tile(over, pressed);
                    for bg in [start, end] {
                        assert!(contrast(t.text, bg) >= 7.);
                        assert!(contrast(t.muted, bg) >= 4.5);
                    }
                }
            }
            assert!(contrast(t.danger, t.bg) >= 4.5);
            assert!(contrast(t.danger, t.on_primary) >= 4.5);
            assert!(contrast(t.switch_off, t.bg) >= 3.);
            assert!(contrast(t.switch_off, C::WHITE) >= 3.);
        }
    }

    #[test]
    fn application_and_action_icons_are_monochrome_at_source() {
        for (asset, side) in [
            (include_bytes!("../../assets/tray.png").as_slice(), 144),
            (include_bytes!("../../assets/scan.png").as_slice(), 384),
            (include_bytes!("../../assets/pin.png").as_slice(), 416),
        ] {
            let image = image::load_from_memory(asset).unwrap().into_rgba8();
            assert_eq!(image.dimensions(), (side, side));
            assert_eq!(image.get_pixel(0, 0).0[3], 0);
            assert!(image.pixels().any(|p| p.0[3] == 255));
            for p in image.pixels() {
                let [r, g, b, _] = p.0;
                assert_eq!([r, g], [g, b]);
            }
        }
    }
}
