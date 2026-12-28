use super::*;
use crate::motion::Paw;

use super::reactions::{blend, smooth, Reaction};

/// A swat has a different return path. The paw arcs up while the button is
/// down, lands in front of the body, then slides back under the shoulder.
#[derive(Default)]
struct Swat {
    lift: f32,
    reach: f32,
    impact: f32,
}

impl Swat {
    fn new(f: Frame) -> Self {
        if f.pose != Pose::Pounce {
            return Self::default();
        }
        let drop = smooth((f.phase - 0.5) / 0.18);
        let pull = smooth((f.phase - 0.77) / 0.23);
        Self {
            lift: smooth(f.phase * 2.) * (1. - drop),
            reach: drop * (1. - pull),
            impact: smooth((f.phase - 0.64) / 0.04) * (1. - smooth((f.phase - 0.68) / 0.13)),
        }
    }
    fn active(&self) -> f32 {
        self.lift + self.reach
    }
    fn uses(&self, paw: Paw, side: f32) -> bool {
        self.active() > 0.001
            && match paw {
                Paw::Left => side < 0.,
                Paw::Right => side > 0.,
                Paw::Both => true,
            }
    }
}

// Project distance along the spine and across the shoulders onto a slightly
// elevated camera. Positive depth is towards the viewer.
fn project(yaw: f32, forward: f32, across: f32) -> XY {
    let (s, c) = yaw.sin_cos();
    (s * forward + c * across, c * forward - s * across)
}

struct Leg {
    hip: XY,
    foot: XY,
    front: bool,
    depth: f32,
    side: f32,
}

impl Brush<'_> {
    fn tail(&mut self, f: Frame, rump: XY, bob: f32, tuck: f32, r: &Reaction) {
        if f.pose == Pose::Busy {
            self.busy_tail(f, (rump.0, rump.1 + 6.));
            return;
        }
        let (s, c) = f.tail_yaw.sin_cos();
        let gait = f.stride;
        let (wave, sway) = (f.phase * TAU).sin_cos();
        let root = (rump.0, rump.1 + 7. - gait * 9.);
        // Low, curled tip while sitting. When running, carry the tail high
        // and out to one side so it stays clear of the face on a head-on view.
        let reach = s * (35. - gait * 7. + wave * 2.) + c * (24. * gait);
        let back = (-f.yaw.cos()).max(0.) * gait;
        let flick = Swat::new(f).reach;
        let tip = (
            (root.0 - reach + c * sway * 3.).clamp(7., 93.),
            73. - flick * 14. - gait * (45. - c * c * 11.)
                + 2.2 * wave
                + bob
                + 3.0 * sway * gait
                + 9. * back,
        );
        let a = (
            root.0 - reach * 0.42 + c * wave * gait * 3.,
            79. - gait * 18. - c * 2. - back * 10.,
        );
        let b = (
            (tip.0 - s * (6. + sway * 4.) - c * wave * 6.).clamp(7., 93.),
            80. - gait * 39. - back * 8.,
        );
        let d = f.roll_sign;
        let point = |start: XY, rolled: XY, high: XY, wrapped: XY, flat: XY| {
            let p = blend(start, rolled, tuck);
            let p = blend(p, high, r.bow);
            let p = blend(p, wrapped, r.curl);
            blend(p, flat, r.fall)
        };
        let path = curve(
            point(
                root,
                (50. - d * 14., 64.),
                (50. - d * 20., 51.),
                (50. - r.side * 21., 64.),
                (50. - d * 23., 62.),
            ),
            point(
                a,
                (50. - d * 36., 44.),
                (50. - d * 43., 47.),
                (50. - r.side * 43., 81.),
                (50. - d * 44., 61.),
            ),
            point(
                b,
                (50. + d * 3., 26.),
                (50. - d * 39., 21.),
                (50. - r.side * 8., 84.),
                (50. - d * 46., 72.),
            ),
            point(
                tip,
                (50. + d * 18., 48.),
                (50. - d * (31. + sway * 4.), 21. + wave * 4.),
                (50. + r.side * 10., 77. + bob),
                (50. - d * 42., 57. + sway * 5.),
            ),
        );
        self.line(&path, 5.45, if back > 0. { 0x22222c } else { 0x16161e });
    }

    // Join two rounded masses with a shallow inward curve along the back.
    // The tangent is computed after projection so it works even end-on.
    fn torso(&mut self, (x, y): XY, (u, v): XY, gait: f32) {
        let (dx, dy) = (x - u, y - v);
        let len = dx.hypot(dy).max(0.001);
        let (tx, ty) = (dx / len, dy / len);
        let chest = 12.7;
        let hip = 15.8 - 2.2 * gait;
        let mut p = PathBuilder::new();
        // Clockwise winding unions the two circles and the waist. When the
        // spine points at the camera the circles can coincide completely.
        p.push_circle(u, v, hip);
        p.push_circle(x, y, chest);
        p.move_to(x - ty * chest, y + tx * chest);
        p.quad_to(
            (x + u) * 0.5 - ty * 11.,
            (y + v) * 0.5 + tx * 11.,
            u - ty * hip,
            v + tx * hip,
        );
        p.line_to(u + ty * hip, v - tx * hip);
        p.quad_to(
            (x + u) * 0.5 + ty * 11.,
            (y + v) * 0.5 - tx * 11.,
            x + ty * chest,
            y - tx * chest,
        );
        p.close();
        self.shade(&p.finish().unwrap(), (u - 3., v - 4.), 22., 0x24242f, INK);
    }

    fn leg(&mut self, leg: &Leg) {
        let Leg {
            hip,
            foot,
            front,
            depth,
            ..
        } = *leg;
        let (x, y) = hip;
        let (u, v) = foot;
        let knee = (x + u) * 0.5 + if front { 0. } else { (x - u) * 0.35 };
        let mut p = PathBuilder::new();
        let r = if front { 5.2 } else { 6.2 };
        p.move_to(x - r, y);
        p.cubic_to(x - r, y + 7., knee - 4.4, v - 6., u - 4.3, v - 0.6);
        p.cubic_to(u - 4.8, v + 5.4, u + 4.9, v + 5.4, u + 4.3, v - 0.6);
        p.cubic_to(knee + 4.4, v - 6., x + r, y + 7., x + r, y);
        p.cubic_to(x + r, y - r * 1.4, x - r, y - r * 1.4, x - r, y);
        let path = p.finish().unwrap();
        if depth < 0. {
            self.fill(&path, INK, 255);
        } else {
            self.shade(&path, (x - 1.8, y + 5.), 14., 0x24242f, 0x101016);
        }
    }

    fn swat(&mut self, leg: &Leg, paw: Paw, swat: &Swat) {
        let d = leg.side;
        let both = paw == Paw::Both;
        let up = (50. + d * if both { 25. } else { 29. }, 34.);
        let down = (50. + d * if both { 17. } else { 33. }, 76.);
        let (x, y) = blend(leg.foot, up, swat.lift);
        let (x, y) = (
            x + (down.0 - leg.foot.0) * swat.reach,
            y + (down.1 - leg.foot.1) * swat.reach,
        );
        let x = x + d * swat.lift * (1. - swat.lift) * 8.;
        let bend = swat.lift * 9.;
        self.line(
            &curve(
                leg.hip,
                (leg.hip.0 + d * 3., leg.hip.1 + 9.),
                (x - d * 6., y + bend),
                (x, y),
            ),
            9.4,
            FUR,
        );
        let r = 4.4 + 2.7 * swat.active();
        self.shade(
            &oval((x, y), r, 4. + swat.lift * 3.8),
            (x - 2., y - 2.),
            10.,
            0x353440,
            0x12121a,
        );
        let pad = smooth((swat.lift - 0.3) / 0.45);
        if pad > 0.01 {
            self.dot((x, y + 1.8 * pad), 3.35 * pad, 2.8 * pad, 0xe49391);
            for n in [-1., 0., 1.] {
                self.dot(
                    (x + n * 3.5 * pad, y - (3.4 - n * n) * pad),
                    1.28 * pad,
                    1.5 * pad,
                    0xffb4ac,
                );
            }
        }
        if swat.impact > 0.1 {
            let t = swat.impact;
            for n in [-1., 0., 1.] {
                let (u, v) = (x + d * 9., y + n * 2.7);
                self.line(
                    &curve(
                        (u, v),
                        (u, v),
                        (u + d * t, v + n * t),
                        (u + d * 4. * t, v + n * 2.8 * t),
                    ),
                    1.5 * t,
                    INK,
                );
            }
        }
    }

    pub(super) fn draw(&mut self, mut f: Frame) {
        let base = self.t;
        let reaction = Reaction::new(&mut f);
        let a = f.phase * TAU * if f.pose == Pose::Purr { 4. } else { 1. };
        let (sin, cos) = a.sin_cos();
        let swat = Swat::new(f);
        let lift = swat.lift;
        let (roll, turn, land) = if f.pose == Pose::Roll {
            // Tuck before leaving the ground, unwind after the feet are below us.
            let tuck = smooth(f.phase / 0.22) * smooth((1. - f.phase) / 0.22);
            let turn = smooth((f.phase - 0.10) / 0.8);
            let land = smooth((f.phase - 0.78) / 0.10) * smooth((1. - f.phase) / 0.12);
            (tuck, turn, land)
        } else {
            (0., 0., 0.)
        };
        let strike = match f.paw {
            Paw::Left => -1.,
            Paw::Right => 1.,
            Paw::Both => 0.,
        };
        // Face the tapping paw, with both forelegs still planted on entry.
        let weight = swat.active();
        if weight > 0. {
            let aim = |from: f32, target: f32| {
                from + ((target - from + TAU * 0.5).rem_euclid(TAU) - TAU * 0.5) * weight
            };
            f.yaw = aim(f.yaw, strike * 0.36);
            f.head_yaw = aim(f.head_yaw, strike * 0.32);
        }
        f.look_y += (0.84 - f.look_y) * swat.reach;
        let wobble = reaction.wobble;
        let walk = f.stride;
        let run = f.pose == Pose::Run;
        let stride = walk * if run { 9. } else { 6. };
        let bob = if f.pose == Pose::Busy {
            // Anchor the tail base and seated silhouette throughout the loop.
            0.
        } else {
            0.8 * sin * (1. - walk) - cos * cos * stride * 0.4 - lift * 3.
        };
        let (s, c) = f.yaw.sin_cos();
        let w = 35. + walk * (10. * s.abs() - 6.) - 8. * roll;
        self.t = base.pre_translate(50., 80.).pre_scale(w, 5.8);
        let at = Point::from_xy(0., 0.);
        let shadow = RadialGradient::new(
            at,
            at,
            1.,
            vec![
                GradientStop::new(0., color(INK, 49)),
                GradientStop::new(1., color(INK, 0)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap();
        self.paint(&oval((0., 0.), 1., 1.), shadow);
        self.t = base;
        if f.pose == Pose::Roll {
            let zoom = 1. - 0.03 * roll;
            self.t = base
                .pre_translate(50., 56. - roll * 4. + land * 2.)
                .pre_rotate(f.roll_sign * turn * 360.)
                .pre_scale(zoom + land * 0.05, zoom - land * 0.10)
                .pre_translate(-50., -56.);
        }
        let stage = self.t;
        let rump = (
            50. - s * (7.5 + 5. * walk),
            63. + bob - 5. * walk - c * walk * 2.5,
        );
        let chest = (
            50. + s * (4. + 6. * walk),
            54. + bob + 3. * walk + c * walk * 2.5,
        );
        let rump = blend(rump, (50. - f.roll_sign * 7., 55.), roll);
        let chest = blend(
            (
                chest.0 + 8. * strike * swat.reach,
                chest.1 + 8. * swat.reach,
            ),
            (50. + f.roll_sign * 6., 49.),
            roll,
        );
        let (chest, rump) = reaction.spine(chest, rump);
        let rear_view = c < 0. || roll > 0.45 || reaction.curl > 0.55;
        if !rear_view {
            self.tail(f, rump, bob, roll, &reaction);
        }

        // The two diagonals alternate. While a foot is raised, its local
        // forward displacement increases. On contact it travels backwards.
        let mut legs = [(-1., -1.), (-1., 1.), (1., -1.), (1., 1.)].map(|(end, side)| {
            let front = end > 0.;
            let sign = side * end;
            let along = if front {
                8. + 4. * walk
            } else {
                -9. - 4. * walk
            };
            let across = side
                * if front {
                    5.3 + 1.1 * walk
                } else {
                    11. - 4. * walk
                };
            let (x, z) = project(f.yaw, along, across);
            let (u, v) = project(f.yaw, along + sin * stride * sign, across);
            let hip = (50. + x, if front { chest.1 + 4. } else { rump.1 + 3. });
            let foot = (
                50. + u,
                PAW_Y + (0.13 + 0.10 * walk) * v - (sign * cos).max(0.) * walk * 9.,
            );
            let hip = blend(hip, (50. + end * f.roll_sign * 7., 55.), roll);
            let foot = blend(foot, (50. + end * f.roll_sign * 3., 69.), roll);
            let (hip, foot) = reaction.limb(hip, foot, front, side);
            Leg {
                hip,
                foot,
                front,
                depth: z,
                side,
            }
        });
        legs.sort_by(|a, b| a.depth.total_cmp(&b.depth));
        let mut painted = false;
        for leg in &legs {
            if !painted && leg.depth >= 0. && roll < 0.48 && reaction.curl < 0.6 {
                self.torso(chest, rump, walk);
                painted = true;
            }
            if !swat.uses(f.paw, leg.side) || !leg.front {
                self.leg(leg);
            }
        }
        if !painted {
            self.torso(chest, rump, walk);
        }
        let hx = 50. + s * (5.5 + 11. * walk) + f.head_yaw.sin() * 2.5 + wobble * 3.;
        let back = (-c).max(0.) * walk;
        let hy =
            40. + 5. * walk + c * walk * 5.5 - 3. * back + bob * 0.82 - lift + 2. * wobble.abs();
        let (hx, hy) = blend(
            (
                hx + strike * (swat.reach * 12. - lift * 2.),
                hy + swat.reach * 13.,
            ),
            (50. + f.roll_sign * 9., 60.),
            roll,
        );
        let tilt = sin * 2.2 * (1. - walk) + cos * walk * 2.8 + wobble * 11. - lift * strike * 8.
            + strike * swat.reach * 13.
            + roll * f.roll_sign * 103.;
        let ((hx, hy), tilt) = reaction.head((hx, hy), tilt, bob);
        let scale = 1. - 0.10 * back - 0.16 * roll;
        self.t = stage
            .pre_translate(hx, hy)
            .pre_rotate(tilt)
            .pre_scale(scale, scale);
        self.head(f, false);
        self.t = stage;
        if rear_view {
            self.tail(f, rump, bob, roll, &reaction);
        }
        for leg in &legs {
            if leg.front && swat.uses(f.paw, leg.side) {
                self.swat(leg, f.paw, &swat);
            }
        }
        self.accents(f, &reaction);
    }
}
