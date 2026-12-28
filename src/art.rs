//! Original vector artwork. A 100-unit stage scales to the active monitor.
//! Render straight into the reusable surface and convert RGBA to Win32's BGRA.
use crate::motion::{Frame, Pose};
use std::f32::consts::{PI, TAU};
use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Paint, Path, PathBuilder,
    PixmapMut, Point, Rect, SpreadMode, Stroke, Transform,
};

type XY = (f32, f32);
const PAW_Y: f32 = 76.;
const INK: u32 = 0x101019;
const FUR: u32 = 0x242434;
const RIM: u32 = 0x626179;
const LIGHT: u32 = 0x464759;
const MILK: u32 = 0xfff7da;
const HONEY: u32 = 0xffbd45;
const PINK: u32 = 0xf59390;
const MINT: u32 = 0x51dbca;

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
    fn fill(&mut self, p: &Path, col: u32, alpha: u8) {
        let mut paint = Paint::default();
        paint.set_color(color(col, alpha));
        self.canvas
            .fill_path(p, &paint, FillRule::Winding, self.t, None);
    }

    fn fur(&mut self, p: &Path) {
        let rect = p.bounds();
        let paint = Paint {
            shader: LinearGradient::new(
                Point::from_xy(0., rect.top()),
                Point::from_xy(0., rect.bottom()),
                vec![
                    GradientStop::new(0., color(LIGHT, 255)),
                    GradientStop::new(0.48, color(FUR, 255)),
                    GradientStop::new(1., color(INK, 255)),
                ],
                SpreadMode::Pad,
                Transform::identity(),
            )
            .unwrap(),
            ..Default::default()
        };
        self.canvas
            .fill_path(p, &paint, FillRule::Winding, self.t, None);
        self.line(p, 1.25, RIM);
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

    fn tail(&mut self, p: &Path) {
        self.line(p, 9.4, RIM);
        self.line(p, 7.4, FUR);
    }

    fn star(&mut self, (x, y): XY, r: f32) {
        let mut path = PathBuilder::new();
        for i in 0..8 {
            let a = i as f32 * TAU / 8.;
            let k = if i % 2 == 0 { r } else { r * 0.36 };
            let (px, py) = (x + k * a.cos(), y + k * a.sin() * 1.23);
            if i == 0 {
                path.move_to(px, py);
            } else {
                path.line_to(px, py);
            }
        }
        path.close();
        let path = path.finish().unwrap();
        self.line(&path, 1.4, INK);
        self.fill(&path, HONEY, 255);
    }

    fn eye(&mut self, x: f32, y: f32, close: bool, dizzy: bool, glance: f32, look: f32) {
        if close {
            self.line(
                &curve(
                    (x - 5., y),
                    (x - 3., y + 3.8),
                    (x + 3., y + 3.8),
                    (x + 5., y),
                ),
                2.1,
                MILK,
            );
        } else if dizzy {
            for d in [-1., 1.] {
                self.line(
                    &curve(
                        (x - 3.4, y - d * 3.4),
                        (x, y),
                        (x, y),
                        (x + 3.4, y + d * 3.4),
                    ),
                    2.4,
                    HONEY,
                );
            }
        } else {
            self.dot((x, y), 6.4, 7.15, INK);
            self.dot((x, y), 5.45, 6.25, HONEY);
            self.dot((x, y - 1.1), 5.2, 4.8, MILK);
            let pupil = (x + glance, y + 1.45 * look);
            self.dot(pupil, 3.65, 4.7, INK);
            self.dot((pupil.0 - 1., pupil.1 - 2.1), 1.55, 1.55, 0xffffff);
        }
    }

    fn head(&mut self, frame: Frame, tilt: f32, face_only: bool) {
        let saved = self.t;
        self.t = saved.pre_rotate(tilt);
        // Local origin between the cheeks. Soft ear tips keep a readable silhouette at 32 px.
        let mut p = PathBuilder::new();
        p.move_to(-24., -2.);
        p.cubic_to(-26., -33., -24., -34., -9., -20.);
        p.quad_to(0., -22.7, 9., -20.);
        p.cubic_to(25., -34., 26., -32., 24., -2.);
        p.cubic_to(28., 12., 17., 19., 0., 19.);
        p.cubic_to(-17., 19., -28., 12., -24., -2.);
        p.close();
        self.fur(&p.finish().unwrap());
        for d in [-1., 1.] {
            let mut ear = PathBuilder::new();
            ear.move_to(13. * d, -17.4);
            ear.quad_to(21. * d, -26., 21. * d, -22.);
            ear.line_to(20.5 * d, -11.);
            ear.close();
            self.fill(&ear.finish().unwrap(), 0xdc807e, 255);
            self.line(
                &curve((18. * d, 6.), (21. * d, 5.), (24. * d, 5.), (28. * d, 4.)),
                1.35,
                RIM,
            );
            self.line(
                &curve((18. * d, 9.), (22. * d, 9.), (24. * d, 10.), (27. * d, 11.)),
                1.35,
                RIM,
            );
        }
        let (dx, glance) = match frame.pose {
            Pose::Walk | Pose::Run | Pose::Pounce => (4.2, 1.25),
            _ => (0., 0.),
        };
        let look = frame.look_y.clamp(-1., 1.);
        let y = 1. + look * 2.;
        let shut = frame.pose == Pose::Sleep
            || (frame.pose == Pose::Idle && (0.46..0.51).contains(&frame.phase) && !face_only);
        for d in [-1., 1.] {
            self.eye(
                dx + d * 10.2,
                y,
                shut,
                frame.pose == Pose::Dizzy,
                glance,
                look,
            );
            self.line(
                &curve(
                    (dx, y + 9.),
                    (dx + d * 1.5, y + 11.6),
                    (dx + d * 3.1, y + 11.),
                    (dx + d * 4., y + 9.7),
                ),
                1.2,
                0xccc3bc,
            );
        }
        self.dot((dx, y + 7.4), 2.15, 1.5, PINK);
        self.t = saved;
    }

    fn draw(&mut self, f: Frame) {
        let a = TAU * f.phase;
        let (sin, cos) = a.sin_cos();
        let asleep = f.pose == Pose::Sleep;
        let rolling = f.pose == Pose::Roll;
        let walking = matches!(f.pose, Pose::Walk | Pose::Run);
        let stride = match f.pose {
            Pose::Walk => 5.,
            Pose::Run => 9.,
            _ => 0.,
        };
        let leap = if f.pose == Pose::Pounce {
            (PI * f.phase).sin().powi(2)
        } else {
            0.
        };
        let wobble = if f.pose == Pose::Dizzy {
            (a * 2.).sin()
        } else {
            0.
        };
        let bob = if walking {
            -cos.abs() * stride * 0.52
        } else {
            sin * 0.95
        } - leap * 7.;
        let base = self.t;
        self.fill(&oval((49., 80.), 31. - leap * 6., 3.6), 0x10111e, 47);
        if rolling {
            self.t = base
                .pre_translate(50., 49. - (PI * f.phase).sin() * 7.)
                .pre_rotate(f.phase * 360.)
                .pre_scale(0.83, 0.83)
                .pre_translate(-50., -50.);
        }
        let body = if walking {
            (41., 57. + bob)
        } else if asleep {
            (44., 65. + bob)
        } else {
            (45., 58. + bob)
        };
        if !asleep {
            let end = if walking {
                (9., 36. + sin * 8.)
            } else {
                (14. + sin * 6., 42. + cos * 5.)
            };
            self.tail(&curve(
                (body.0, body.1 + 7.),
                (11., 78.),
                (6., 54. + cos * 9.),
                end,
            ));
        }
        // The unmirrored cat faces right. Lift a paw only while its x
        // increases, so it pushes back on the ground. Diagonal paws move together.
        let [near_front, near_rear] =
            [1., -1.].map(|sign| (sign * sin * stride, (sign * cos).max(0.) * 8.));
        if walking {
            self.leg(34., body.1, near_front, true);
            self.leg(55., body.1, near_rear, true);
        }
        let (w, h) = if walking {
            (22., 15.)
        } else if asleep {
            (27., 14.)
        } else {
            (19., 20.)
        };
        self.fur(&oval(body, w, h));
        if walking {
            self.leg(29., body.1, near_rear, false);
            self.leg(50., body.1, near_front, false);
        } else if !asleep {
            self.dot((34., PAW_Y + bob.min(0.)), 8., 4.4, INK);
            self.dot((59., PAW_Y + bob.min(0.)), 8., 4.4, INK);
        }
        let (x, y, tilt) = if walking {
            (62., 44. + bob, cos * 3.)
        } else if asleep {
            (60., 56. + bob, 9.)
        } else {
            (
                50. + leap * 10. + wobble * 4.,
                42. + bob,
                sin * 3. + wobble * 15. - leap * 9.,
            )
        };
        if !asleep {
            self.line(
                &curve(
                    (x - 15., y + 13.),
                    (x - 9., y + 22.),
                    (x + 7., y + 21.),
                    (x + 13., y + 14.),
                ),
                5.6,
                MINT,
            );
            self.dot((x + 1., y + 22.), 4.2, 4.2, 0x955427);
            self.dot((x + 1., y + 21.), 3.7, 3.6, HONEY);
            self.dot((x, y + 20.), 1.4, 1.4, MILK);
        }
        let stage = self.t;
        self.t = stage.pre_translate(x, y);
        self.head(f, tilt, false);
        self.t = stage;
        if asleep {
            self.tail(&curve(
                (21., 59. + bob),
                (5., 77.),
                (37., 81.),
                (57., 76. + bob),
            ));
            let mut z = PathBuilder::new();
            let b = 25. - f.phase * 13.;
            z.move_to(22., b);
            z.line_to(30., b);
            z.line_to(22., b + 9.);
            z.line_to(30., b + 9.);
            let z = z.finish().unwrap();
            self.t = if f.facing_left {
                base.pre_translate(52., 0.).pre_scale(-1., 1.)
            } else {
                base
            };
            self.line(&z, 4.4, FUR);
            self.line(&z, 2., MINT);
        } else if f.pose == Pose::Dizzy {
            for i in 0..3 {
                let t = a + i as f32 * TAU / 3.;
                self.star((50. + 30. * t.cos(), 11. + t.sin() * 4.), 4.2);
            }
        } else if leap > 0.01 {
            let paw = (63. + leap * 21., 69. - leap * 32.);
            self.line(
                &curve((55., 63.), (65., 64.), (paw.0 - 5., paw.1 + 5.), paw),
                10.,
                FUR,
            );
            self.fur(&oval(paw, 8., 8.5));
            self.dot((paw.0, paw.1 + 1.), 3.9, 3.2, PINK);
            for d in [-1., 0., 1.] {
                self.dot((paw.0 + d * 4., paw.1 - 3.8 + d * d), 1.45, 1.6, PINK);
            }
            if leap > 0.65 {
                self.star((91., 23.), 5. * leap);
            }
        }
    }

    fn leg(&mut self, x: f32, y: f32, (dx, lift): XY, far: bool) {
        let foot = (x + dx, PAW_Y - lift);
        let p = curve(
            (x, y + 3.),
            (x + dx * 0.4, y + 8.),
            (foot.0 - 2., foot.1 - 1.),
            foot,
        );
        let col = if far { INK } else { FUR };
        self.line(&p, 7.5, col);
        self.dot((foot.0 + 1.5, foot.1), 5.5, 3.6, col);
    }
}

/// Pixels are premultiplied, top-down BGRA, ready for UpdateLayeredWindow.
pub fn render(pixels: &mut [u8], side: u32, frame: Frame, face_only: bool) {
    let canvas = PixmapMut::from_bytes(pixels, side, side).expect("invalid square surface");
    let k = side as f32 / 100.;
    let t = Transform::from_scale(k, k);
    let mut b = Brush { canvas, t };
    b.canvas.fill(Color::TRANSPARENT);
    if face_only {
        b.t = t.pre_translate(50., 58.).pre_scale(1.78, 1.78);
        b.head(frame, 0., true);
    } else {
        if frame.facing_left {
            b.t = t.pre_translate(100., 0.).pre_scale(-1., 1.);
        }
        b.draw(frame);
    }
    for pixel in b.canvas.data_mut().as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::Point;

    #[test]
    fn planted_paws_push_back_in_both_directions() {
        // Check the actual sprite, including the left-facing mirror. At mid-step
        // only the two planted paws reach this row. The shadow is translucent.
        for pose in [Pose::Walk, Pose::Run] {
            for facing_left in [false, true] {
                let contacts = |phase| {
                    let frame = Frame {
                        center: Point::default(),
                        pose,
                        facing_left,
                        phase,
                        look_y: 0.,
                    };
                    let mut pixels = vec![0; 100 * 100 * 4];
                    render(&mut pixels, 100, frame, false);
                    let start = PAW_Y as usize * 100;
                    let row = &pixels.as_chunks::<4>().0[start..start + 100];
                    let left = row.iter().position(|p| p[3] > 128).unwrap();
                    let right = row.iter().rposition(|p| p[3] > 128).unwrap();
                    [left, right]
                };
                // Each half-cycle plants the opposite diagonal pair.
                for mid in [0.0_f32, 0.5] {
                    let before = contacts((mid - 1. / 12.).rem_euclid(1.));
                    let after = contacts(mid + 1. / 12.);
                    for (x0, x1) in before.into_iter().zip(after) {
                        assert!(
                            if facing_left { x1 > x0 } else { x1 < x0 },
                            "{pose:?} facing_left={facing_left} phase={mid}: {x0} -> {x1}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn every_pose_draws_a_premultiplied_sprite_on_a_clear_background() {
        use Pose::*;
        for pose in [Idle, Walk, Run, Pounce, Roll, Dizzy, Sleep] {
            let mut pixels = vec![255; 80 * 80 * 4];
            for n in 0..16 {
                let frame = Frame {
                    center: Point::default(),
                    pose,
                    facing_left: n % 2 == 0,
                    phase: n as f32 / 16.,
                    look_y: if n < 8 { -1. } else { 1. },
                };
                render(&mut pixels, 80, frame, false);
                let data = pixels.as_chunks::<4>().0;
                assert!(data.iter().any(|p| p[3] == 255));
                assert!(
                    data.iter()
                        .all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]),
                    "{pose:?}, {n}"
                );
                assert!(
                    data[..80].iter().all(|p| p[3] == 0),
                    "clipped {pose:?}, {n}"
                );
                assert_eq!(data.last(), Some(&[0; 4]));
            }
        }
    }
}
