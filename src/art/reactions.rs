//! Pose curves share the same joints as the walk. The last frame before
//! sleep and the first frame after it use the same curled posture.
use super::*;

pub(super) fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

pub(super) fn blend(a: XY, b: XY, t: f32) -> XY {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

pub(super) fn ramp(t: f32, start: f32, end: f32) -> f32 {
    smooth((t - start) / (end - start))
}

#[derive(Default)]
pub(super) struct Reaction {
    pub bow: f32,
    pub curl: f32,
    pub fall: f32,
    pub wobble: f32,
    pub lean: f32,
    pub lift: f32,
    pub side: f32,
}

impl Reaction {
    pub fn new(f: &mut Frame) -> Self {
        let t = f.phase;
        let d = f.roll_sign;
        let mut r = Self {
            side: d,
            ..Default::default()
        };
        match f.pose {
            Pose::Busy => {
                // Let the tail do the work. Keep both forepaws planted.
                r.lean = (TAU * t).sin() * 0.4;
                f.yaw = d * 0.74;
                f.head_yaw = d * 0.28;
            }
            Pose::Purr => {
                // Lead with the head, take little steps, and finish with
                // a cheek rub. Staggering the turns lets the tail trail.
                let turn = ramp(t, 0.12, 0.82);
                f.head_yaw += d * TAU * ramp(t, 0.075, 0.77);
                f.yaw += d * TAU * turn;
                f.tail_yaw += d * TAU * ramp(t, 0.16, 0.87);
                let spin = ramp(t, 0.02, 0.215) * ramp(t, 0.91, 0.72);
                f.stride = spin * 0.83;
                r.lean = ramp(t, 0., 0.09) * ramp(t, 0.24, 0.10) * 0.6
                    + ramp(t, 0.72, 0.87) * ramp(t, 1., 0.9);
            }
            Pose::Stretch => {
                r.bow = ramp(t, 0., 0.33) * ramp(t, 0.9, 0.56);
                r.curl = ramp(t, 0.56, 1.);
            }
            Pose::Sleep => {
                r.side = f.yaw.sin().signum();
                r.curl = 1.;
            }
            Pose::Wake => {
                r.curl = ramp(t, 0.83, 0.09);
                r.lift = ramp(t, 0.36, 0.74) * ramp(t, 1., 0.76);
                r.lean = 0.45 * (TAU * t).sin() * ramp(t, 0.22, 0.52);
            }
            Pose::Dizzy => {
                r.wobble = (TAU * 4. * t).sin() * ramp(t, 0.42, 0.28);
                // Lose balance, land on one cheek, bounce once, then stand.
                r.fall = ramp(t, 0.26, 0.42) * ramp(t, 0.96, 0.73);
                r.lift = 0.8 * ramp(t, 0.42, 0.47) * ramp(t, 0.55, 0.47);
                f.head_yaw += (d * 0.12 - f.head_yaw) * r.fall;
            }
            _ => {}
        }
        r
    }

    pub fn spine(&self, chest: XY, rump: XY) -> (XY, XY) {
        let d = self.side;
        let chest = blend(chest, (50. + d * 11., 64.), self.bow);
        let rump = blend(rump, (50. - d * 16., 49.), self.bow);
        let chest = blend(chest, (50. + d * 5., 66.), self.curl);
        let rump = blend(rump, (50. - d * 13., 64.), self.curl);
        (
            blend(chest, (50., 61.), self.fall),
            blend(rump, (50. - d * 17., 61.), self.fall),
        )
    }

    pub fn limb(&self, hip: XY, paw: XY, front: bool, side: f32) -> (XY, XY) {
        let d = self.side;
        let (shoulder, reach) = if front { (11., 36.) } else { (-16., -18.) };
        let hip = blend(
            hip,
            (50. + d * shoulder, if front { 65. } else { 53. }),
            self.bow,
        );
        let paw = blend(
            paw,
            (50. + d * reach + side * 3., 76. - side * d * 2.7),
            self.bow,
        );
        let hip = blend(
            hip,
            (50. + d * if front { 4. } else { -11. }, 65.),
            self.curl,
        );
        let paw = blend(
            paw,
            (50. + d * if front { 10. } else { -8. }, 72.),
            self.curl,
        );
        let hip = blend(
            hip,
            (50. + d * if front { 2. } else { -18. }, 63.),
            self.fall,
        );
        let paw = blend(
            paw,
            (
                50. + d * if front { 9. } else { -24. } + side * 4.,
                75. - side * d * 2.,
            ),
            self.fall,
        );
        (hip, paw)
    }

    pub fn head(&self, center: XY, tilt: f32, bob: f32) -> (XY, f32) {
        let d = self.side;
        let center = blend(center, (50. + d * 18., 59.), self.bow);
        let center = blend(center, (50. + d * 12., 60. + bob * 0.55), self.curl);
        let (x, y) = blend(center, (50. + d * 15., 60.), self.fall);
        let tilt = tilt * (1. - self.fall) * (1. - self.curl)
            + d * (self.bow * 8. + self.curl * 7. + self.lean * 10. + self.fall * 76.);
        (
            (
                x + d * self.lean * 3.,
                y + self.lean.abs() * 1.9 - self.lift * 3.,
            ),
            tilt,
        )
    }
}

impl Brush<'_> {
    /// Sweep the tip around a circle beside the cheek. The bend follows
    /// a quarter turn behind, while the base stays attached to the rump.
    pub(super) fn busy_tail(&mut self, f: Frame, root: XY) {
        let d = f.roll_sign;
        let (s, c) = (TAU * f.phase).sin_cos();
        let cx = 50. - d * 30.5;
        let cy = 39.;
        // The last section is a quarter circle. Match the tangent of the
        // lower curve to it so the tip curls continuously through the join.
        let radius = 11.6;
        let k = 0.552_284_8 * radius;
        let bend = (cx + d * radius * s, cy - radius * c);
        let tip = (cx + d * radius * c, cy + radius * s);
        let pull = 13. - 10. * s.powi(4);
        let mut path = PathBuilder::new();
        path.move_to(root.0, root.1);
        path.cubic_to(
            cx - d * (13. + 6. * s),
            72.,
            bend.0 - d * pull * c,
            bend.1 - pull * s,
            bend.0,
            bend.1,
        );
        path.cubic_to(
            bend.0 + d * k * c,
            bend.1 + k * s,
            tip.0 + d * k * s,
            tip.1 - k * c,
            tip.0,
            tip.1,
        );
        self.line(&path.finish().unwrap(), 5.7, FUR);
    }

    pub(super) fn accents(&mut self, f: Frame, r: &Reaction) {
        let t = f.phase;
        match f.pose {
            Pose::Sleep => {
                let (x, y) = (50. - 22. * r.side, 37. - t * 16.);
                let mut z = PathBuilder::new();
                z.move_to(x - 3., y);
                z.line_to(x + 3., y);
                z.line_to(x - 3., y + 7.);
                z.line_to(x + 3., y + 7.);
                self.line(&z.finish().unwrap(), 1.8, 0x464354);
            }
            Pose::Dizzy => {
                let size = 3.8 * ramp(t, 0.9, 0.72);
                if size > 0.1 {
                    for i in 0..3 {
                        let a = TAU * (t * 2. + i as f32 / 3.);
                        let x = 50. + r.side * 12. * r.fall + (29. - 7. * r.fall) * a.cos();
                        self.star((x, 12.5 + r.fall * 18.5 + a.sin() * 4.), size);
                    }
                }
            }
            Pose::Purr if t > 0.73 => {
                let u = (t - 0.73) / 0.27;
                let k = ramp(u, 0., 0.24) * ramp(u, 1., 0.77);
                if k > 0.04 {
                    let saved = self.t;
                    self.t = saved
                        .pre_translate(50. - r.side * (24. + 4. * u), 26. - 14. * u)
                        .pre_rotate(-12. * r.side)
                        .pre_scale(k, k);
                    let mut p = PathBuilder::new();
                    p.move_to(0., 5.);
                    p.cubic_to(-11., -1., -5., -9., 0., -4.);
                    p.cubic_to(5., -9., 11., -1., 0., 5.);
                    let p = p.finish().unwrap();
                    self.line(&p, 1.2, 0x873944);
                    self.fill(&p, 0xff8390, 255);
                    self.t = saved;
                }
            }
            _ => {}
        }
    }
}
