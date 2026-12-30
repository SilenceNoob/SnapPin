//! Original line icons. A 24 point design grid keeps the toolbar independent
//! of desktop icon themes and installed emoji fonts.
use crate::markup::Tool;
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, vec2};

#[derive(Clone, Copy)]
pub enum Icon {
    Scan,
    Pin,
    Copy,
    Save,
    Close,
    Check,
    Undo,
    Redo,
    More,
    Photo,
    History,
    Layers,
    Gear,
    Sun,
    Moon,
    Exit,
    Folder,
    Back,
    Forward,
    Trash,
    Eye,
    Hidden,
    Pass,
    Locate,
    RotateLeft,
    RotateRight,
    FlipH,
    FlipV,
    Size,
    Edit,
    Minus,
    Plus,
    Keyboard,
    Unlock,
    Tool(Tool),
}

pub fn icon(p: &Painter, ic: Icon, center: Pos2, size: f32, color: Color32) {
    let k = size / 24.;
    let pt = |x: f32, y: f32| center + vec2(x - 12., y - 12.) * k;
    let stroke = Stroke::new((k * 1.85).max(1.25), color);
    let line = |path: &[(f32, f32)]| {
        p.line(path.iter().map(|&(x, y)| pt(x, y)).collect(), stroke);
    };
    let ring = |x, y, r: f32| {
        p.circle_stroke(pt(x, y), k * r, stroke);
    };
    let dot = |x, y, r: f32| {
        p.circle_filled(pt(x, y), k * r, color);
    };
    let rect = |x, y, w: f32, h: f32, r: f32| {
        p.rect_stroke(
            Rect::from_min_size(pt(x, y), vec2(w, h) * k),
            r * k,
            stroke,
            StrokeKind::Middle,
        );
    };
    let arc = |x: f32, y: f32, r: f32, start: f32, sweep: f32| {
        p.line(
            (0..=24)
                .map(|i| {
                    let angle = (start + sweep * i as f32 / 24.).to_radians();
                    pt(x + r * angle.cos(), y + r * angle.sin())
                })
                .collect(),
            stroke,
        );
    };
    use Icon::*;
    match ic {
        Scan => {
            for (cx, cy, start) in [
                (6., 6., 180.),
                (18., 6., 270.),
                (18., 18., 0.),
                (6., 18., 90.),
            ] {
                arc(cx, cy, 3., start, 90.);
            }
            for edge in [3., 21.] {
                for (a, b) in [(6., 9.), (15., 18.)] {
                    line(&[(a, edge), (b, edge)]);
                    line(&[(edge, a), (edge, b)]);
                }
            }
            rect(7.5, 8., 9., 8., 1.5);
        }
        Pin => {
            // A rounded cap, narrow stem and flared collar. The outline is
            // optically centered within the same grid as the other tools.
            line(&[
                (13., 2.8),
                (13.8, 2.2),
                (14.7, 2.5),
                (21.5, 9.3),
                (21.8, 10.2),
                (21.2, 11.),
                (19.6, 11.3),
                (18.4, 10.8),
                (14.7, 15.8),
                (14.6, 18.4),
                (13.9, 19.8),
                (4.2, 10.1),
                (5.6, 9.4),
                (8.2, 9.3),
                (13.2, 5.6),
                (12.7, 4.4),
                (13., 2.8),
            ]);
            line(&[(9., 15.), (2.6, 21.4)]);
        }
        Copy => {
            rect(8., 8., 13., 13., 3.);
            line(&[
                (5., 16.),
                (3., 16.),
                (3., 5.),
                (5., 3.),
                (16., 3.),
                (16., 5.),
            ]);
        }
        Save => {
            line(&[(12., 2.), (12., 15.)]);
            line(&[(6., 10.), (12., 16.), (18., 10.)]);
            line(&[(3., 15.), (3., 20.), (21., 20.), (21., 15.)]);
        }
        Close => {
            line(&[(5., 5.), (19., 19.)]);
            line(&[(19., 5.), (5., 19.)]);
        }
        Check => line(&[(3., 12.), (9., 18.), (21., 5.)]),
        Undo | Redo => {
            let mirror = |v: f32| if matches!(ic, Undo) { v } else { 24. - v };
            line(&[(mirror(9.), 4.), (mirror(3.), 10.), (mirror(9.), 16.)]);
            line(&[(mirror(3.), 10.), (mirror(13.), 10.)]);
            arc(
                mirror(13.),
                18.,
                8.,
                -90.,
                if matches!(ic, Undo) { 90. } else { -90. },
            );
        }
        More => {
            for x in [4.5, 12., 19.5] {
                dot(x, 12., 1.65);
            }
        }
        Photo => {
            rect(2., 4., 20., 16., 3.);
            ring(8., 9., 1.6);
            line(&[(4., 19.), (10., 13.), (13., 16.), (17., 11.), (22., 16.)]);
        }
        History => {
            arc(12., 12., 9., -159., 307.);
            line(&[(3., 3.), (3., 9.), (9., 9.)]);
            line(&[(12., 6.), (12., 12.), (16., 14.)]);
        }
        Layers => {
            line(&[(2., 7.), (12., 2.), (22., 7.), (12., 12.), (2., 7.)]);
            for y in [12., 17.] {
                line(&[(2., y), (12., y + 5.), (22., y)]);
            }
        }
        Gear => {
            for (x, y) in [(9., 5.), (15., 12.), (7., 19.)] {
                line(&[(2., y), (x - 2.5, y)]);
                line(&[(x + 2.5, y), (22., y)]);
                ring(x, y, 2.4);
            }
        }
        Sun => {
            ring(12., 12., 5.);
            for i in 0..8 {
                let d = egui::Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4);
                p.line_segment([center + d * k * 7.5, center + d * k * 11.], stroke);
            }
        }
        Moon => {
            arc(12., 12., 9., 12., 247.);
            arc(17., 7., 8., 61., 148.);
        }
        Exit => {
            arc(12., 12.5, 9., -53., 286.);
            line(&[(12., 1.5), (12., 12.)]);
        }
        Folder => line(&[
            (2., 18.),
            (2., 5.),
            (4., 4.),
            (10., 4.),
            (12., 7.),
            (20., 7.),
            (22., 9.),
            (22., 18.),
            (20., 20.),
            (4., 20.),
            (2., 18.),
        ]),
        Back => line(&[(15., 5.), (8., 12.), (15., 19.)]),
        Forward => line(&[(9., 5.), (16., 12.), (9., 19.)]),
        Trash => {
            line(&[(2., 6.), (22., 6.)]);
            line(&[(9., 6.), (9., 3.), (15., 3.), (15., 6.)]);
            line(&[(5., 6.), (6., 21.), (18., 21.), (19., 6.)]);
            for x in [10., 14.] {
                line(&[(x, 10.), (x, 17.)]);
            }
        }
        Eye | Hidden => {
            let mut pts = Vec::new();
            for x in 0..=20 {
                let t = x as f32 / 20.;
                pts.push(pt(
                    2. + 20. * t,
                    12. - 6.5 * (std::f32::consts::PI * t).sin(),
                ));
            }
            pts.extend(
                pts.clone()
                    .iter()
                    .rev()
                    .map(|v| egui::pos2(v.x, 2. * center.y - v.y)),
            );
            p.line(pts, stroke);
            ring(12., 12., 2.6);
            if matches!(ic, Hidden) {
                line(&[(3., 3.), (21., 21.)]);
            }
        }
        Pass | Tool(crate::markup::Tool::Select) => {
            line(&[
                (4., 3.),
                (20., 10.),
                (13., 12.),
                (18., 19.),
                (15., 21.),
                (10., 14.),
                (7., 20.),
                (4., 3.),
            ]);
            if matches!(ic, Pass) {
                line(&[(3., 3.), (21., 21.)]);
            }
        }
        Locate => {
            ring(12., 12., 7.5);
            dot(12., 12., 2.2);
            for (x, y) in [(0., 1.), (0., -1.), (1., 0.), (-1., 0.)] {
                line(&[(12. + x * 7., 12. + y * 7.), (12. + x * 11., 12. + y * 11.)])
            }
        }
        RotateLeft | RotateRight => {
            let d = if matches!(ic, RotateLeft) { 1. } else { -1. };
            arc(12., 12., 8., if d > 0. { -145. } else { -35. }, d * 290.);
            line(&[(12. - d * 7., 2.), (12. - d * 7., 8.), (12. - d, 8.)]);
        }
        FlipH | FlipV => {
            let tr = |points: &[(f32, f32)]| {
                if matches!(ic, FlipV) {
                    line(&points.iter().map(|&(x, y)| (y, x)).collect::<Vec<_>>())
                } else {
                    line(points)
                }
            };
            tr(&[(12., 2.), (12., 22.)]);
            for x in [1., -1.] {
                tr(&[
                    (12. + x * 3., 5.),
                    (12. + x * 9., 19.),
                    (12. + x * 3., 19.),
                    (12. + x * 3., 5.),
                ]);
            }
        }
        Size => {
            line(&[(12., 4.), (20., 4.), (20., 12.)]);
            line(&[(4., 12.), (4., 20.), (12., 20.)]);
            line(&[(5., 19.), (19., 5.)]);
        }
        Minus => line(&[(4., 12.), (20., 12.)]),
        Plus => {
            line(&[(4., 12.), (20., 12.)]);
            line(&[(12., 4.), (12., 20.)]);
        }
        Keyboard => {
            rect(2., 5., 20., 14., 2.);
            for x in [6., 10., 14., 18.] {
                for y in [9., 12.] {
                    dot(x, y, 0.8);
                }
            }
            line(&[(7., 15.5), (17., 15.5)]);
        }
        Unlock => {
            rect(4., 10., 16., 11., 2.);
            arc(12., 8., 5., 180., 170.);
            line(&[(7., 8.), (7., 10.)]);
            dot(12., 15., 1.5);
        }
        Edit | Tool(crate::markup::Tool::Pen) => line(&[
            (3., 21.),
            (4., 16.),
            (17., 3.),
            (21., 7.),
            (8., 20.),
            (3., 21.),
            (4., 16.),
            (8., 20.),
        ]),
        Tool(tool) => {
            use crate::markup::Tool as T;
            match tool {
                T::Box => rect(3., 5., 18., 14., 2.),
                T::Oval => {
                    p.add(Shape::ellipse_stroke(center, vec2(9.5, 7.5) * k, stroke));
                }
                T::Line => line(&[(4., 20.), (20., 4.)]),
                T::Arrow => {
                    line(&[(4., 20.), (20., 4.)]);
                    line(&[(8., 4.), (20., 4.), (20., 16.)]);
                }
                T::Marker => {
                    line(&[
                        (8., 10.),
                        (15., 3.),
                        (21., 9.),
                        (14., 16.),
                        (8., 10.),
                        (5., 13.),
                        (11., 19.),
                        (14., 16.),
                    ]);
                    line(&[(6., 15.), (2., 19.), (6., 19.), (9., 18.)]);
                }
                T::Text => {
                    line(&[(4., 8.), (4., 4.), (20., 4.), (20., 8.)]);
                    line(&[(12., 4.), (12., 20.)]);
                    line(&[(8., 20.), (16., 20.)]);
                }
                T::Number => {
                    ring(12., 12., 9.);
                    p.text(
                        center,
                        Align2::CENTER_CENTER,
                        "1",
                        FontId::proportional(14. * k),
                        color,
                    );
                }
                T::Mosaic => {
                    for i in 0..3 {
                        for j in 0..3 {
                            let c = if (i + j) % 2 == 0 {
                                color
                            } else {
                                color.gamma_multiply(0.35)
                            };
                            p.rect_filled(
                                Rect::from_min_size(
                                    pt(3. + i as f32 * 6.3, 3. + j as f32 * 6.3),
                                    egui::Vec2::splat(5.5 * k),
                                ),
                                0.6,
                                c,
                            );
                        }
                    }
                }
                T::Blur => {
                    line(&[(5., 14.), (6., 10.), (12., 2.), (18., 10.), (19., 14.)]);
                    arc(12., 14., 7., 0., 180.);
                    arc(12., 14., 3.5, 90., 78.);
                }
                T::Cover => {
                    p.rect_filled(Rect::from_min_max(pt(3., 5.), pt(21., 19.)), k * 2., color);
                }
                T::Erase => {
                    line(&[
                        (10., 20.),
                        (3., 13.),
                        (14., 2.),
                        (22., 10.),
                        (12., 20.),
                        (10., 20.),
                        (22., 20.),
                    ]);
                    line(&[(8., 8.), (16., 16.)]);
                }
                T::Select | T::Pen => unreachable!(),
            }
        }
    }
}
