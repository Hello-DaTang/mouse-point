//! A little ink cat, drawn on a 100-unit stage. The head, spine and tail
//! turn independently. All paths are built at the current viewing angle.
mod body;
mod face;
mod reactions;
#[cfg(test)]
mod tests;

use crate::motion::{Frame, Pose};
use std::f32::consts::TAU;
use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LineJoin, Paint, Path, PathBuilder, PixmapMut, Point,
    RadialGradient, Rect, Shader, SpreadMode, Stroke, Transform,
};

type XY = (f32, f32);
const PAW_Y: f32 = 76.;
const INK: u32 = 0x0c0c12;
const FUR: u32 = 0x191921;
const HONEY: u32 = 0xffbd40;

fn color(rgb: u32, alpha: u8) -> Color {
    Color::from_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, alpha)
}

fn oval((x, y): XY, w: f32, h: f32) -> Path {
    PathBuilder::from_oval(Rect::from_xywh(x - w, y - h, w * 2., h * 2.).unwrap()).unwrap()
}

fn curve(a: XY, b: XY, c: XY, d: XY) -> Path {
    let mut p = PathBuilder::new();
    p.move_to(a.0, a.1);
    p.cubic_to(b.0, b.1, c.0, c.1, d.0, d.1);
    p.finish().unwrap()
}

struct Brush<'a> {
    canvas: PixmapMut<'a>,
    t: Transform,
}

impl Brush<'_> {
    fn paint(&mut self, path: &Path, shader: Shader) {
        let paint = Paint {
            shader,
            ..Default::default()
        };
        self.canvas
            .fill_path(path, &paint, FillRule::Winding, self.t, None);
    }

    fn fill(&mut self, p: &Path, col: u32, alpha: u8) {
        self.paint(p, Shader::SolidColor(color(col, alpha)));
    }

    fn shade(&mut self, p: &Path, (x, y): XY, radius: f32, light: u32, dark: u32) {
        let at = Point::from_xy(x, y);
        let shader = RadialGradient::new(
            at,
            at,
            radius,
            vec![
                GradientStop::new(0., color(light, 255)),
                GradientStop::new(1., color(dark, 255)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap();
        self.paint(p, shader);
    }

    fn dot(&mut self, center: XY, w: f32, h: f32, col: u32) {
        self.fill(&oval(center, w, h), col, 255);
    }

    fn line(&mut self, p: &Path, width: f32, col: u32) {
        let mut paint = Paint::default();
        paint.set_color(color(col, 255));
        let style = Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        };
        self.canvas.stroke_path(p, &paint, &style, self.t, None);
    }

    fn star(&mut self, (x, y): XY, r: f32) {
        let mut p = PathBuilder::new();
        p.move_to(x, y - r * 1.3);
        p.quad_to(x + r * 0.12, y - r * 0.16, x + r, y);
        p.quad_to(x + r * 0.12, y + r * 0.16, x, y + r * 1.3);
        p.quad_to(x - r * 0.12, y + r * 0.16, x - r, y);
        p.quad_to(x - r * 0.12, y - r * 0.16, x, y - r * 1.3);
        let path = p.finish().unwrap();
        self.line(&path, 1.2, INK);
        self.fill(&path, HONEY, 255);
    }
}

/// Pixels are premultiplied, top-down BGRA, ready for UpdateLayeredWindow.
pub fn render(pixels: &mut [u8], side: u32, frame: Frame, face_only: bool) {
    let canvas = PixmapMut::from_bytes(pixels, side, side).expect("invalid square surface");
    let t = Transform::from_scale(side as f32 / 100., side as f32 / 100.);
    let mut b = Brush { canvas, t };
    b.canvas.fill(Color::TRANSPARENT);
    if face_only {
        b.t = t.pre_translate(50., 63.).pre_scale(1.95, 1.95);
        b.head(frame, true);
    } else {
        b.draw(frame);
    }
    finish(b.canvas.data_mut().as_chunks_mut::<4>().0, side as usize);
}

// Only outline the combined silhouette, never the individual joints. Use
// the original alpha so the rim can't grow into the next row of pixels.
fn finish(pixels: &mut [[u8; 4]], side: usize) {
    let alpha: Vec<_> = pixels.iter().map(|p| p[3]).collect();
    let r = ((side + 35) / 72).max(1);
    for (i, p) in pixels.iter_mut().enumerate() {
        p.swap(0, 2);
        if p[3] == 255 || i < side * r || i >= side * (side - r) {
            continue;
        }
        let a = alpha[i - r]
            .max(alpha[i + r])
            .max(alpha[i - side * r])
            .max(alpha[i + side * r]);
        if a > 50 {
            let rim = ((a as u32 - 50) * (255 - p[3] as u32) / 306) as u8;
            for ch in p {
                *ch += rim;
            }
        }
    }
}
