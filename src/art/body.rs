use super::*;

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
    fn tail(&mut self, f: Frame, rump: XY, bob: f32, tuck: f32) {
        let (s, c) = f.tail_yaw.sin_cos();
        let gait = f.stride;
        let (wave, sway) = (f.phase * TAU).sin_cos();
        let root = (rump.0, rump.1 + 7. - gait * 9.);
        // Low, curled tip while sitting. When running, carry the tail high
        // and out to one side so it stays clear of the face on a head-on view.
        let reach = (s * (35. - gait * 7. + wave * 2.) + c * (24. * gait)) * (1. - 0.45 * tuck);
        let back = (-f.yaw.cos()).max(0.) * gait;
        let tip = (
            (root.0 - reach + c * sway * 3.).clamp(7., 93.),
            73. - gait * (45. - c * c * 11.) + 2.2 * wave + bob + 3.0 * sway * gait + 9. * back,
        );
        let a = (
            root.0 - reach * 0.42 + c * wave * gait * 3.,
            79. - gait * 18. - c * 2. - back * 10.,
        );
        let b = (
            (tip.0 - s * (6. + sway * 4.) - c * wave * 6.).clamp(7., 93.),
            80. - gait * 39. - back * 8.,
        );
        let path = curve(root, a, b, tip);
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

    fn swat(&mut self, start: XY, lift: f32, direction: f32) {
        let d = direction;
        let (x, y) = (start.0 + d * 25.5 * lift, PAW_Y + 1. - lift * 46.);
        self.line(
            &curve(
                start,
                (start.0 + d * 4., start.1 + 8.),
                (x - 6. * d, y + lift * 11.),
                (x, y),
            ),
            9.4,
            FUR,
        );
        self.shade(
            &oval((x, y), 7.1, 7.8),
            (x - 2., y - 2.),
            10.,
            0x353440,
            0x12121a,
        );
        if lift > 0.2 {
            self.dot((x, y + 1.8), 3.35, 2.8, 0xe49391);
            for n in [-1., 0., 1.] {
                self.dot((x + n * 3.5, y - 3.4 + n * n), 1.28, 1.5, 0xffb4ac);
            }
        }
        if lift > 0.65 {
            self.star((x + 4.5 * d, y - 12.), 4. * lift);
        }
    }

    fn sleeping(&mut self, f: Frame, bob: f32) {
        let d = f.yaw.sin();
        let base = self.t;
        let belly = (50. - 12. * d, 65. + bob);
        self.shade(
            &oval(belly, 25., 14.),
            (belly.0 - 4., belly.1 - 10.),
            24.,
            0x292936,
            INK,
        );
        self.t = base
            .pre_translate(50. + 14. * d, 60. + bob * 0.65)
            .pre_rotate(9. * d);
        self.head(f, false);
        self.t = base;
        self.line(
            &curve(
                (50. - 28. * d, 64.),
                (50. - 60. * d, 80.),
                (50. - 10. * d, 84.),
                (50. + 11. * d, 77. + bob),
            ),
            6.2,
            FUR,
        );
        let (x, y) = (50. - 26. * d, 39. - f.phase * 16.);
        let mut z = PathBuilder::new();
        z.move_to(x - 3., y);
        z.line_to(x + 3., y);
        z.line_to(x - 3., y + 7.);
        z.line_to(x + 3., y + 7.);
        self.line(&z.finish().unwrap(), 1.8, 0x464354);
    }

    pub(super) fn draw(&mut self, f: Frame) {
        let base = self.t;
        let a = f.phase * TAU;
        let (sin, cos) = a.sin_cos();
        let lift = if f.pose == Pose::Pounce {
            (f.phase * PI).sin().powi(2)
        } else {
            0.
        };
        let roll = if f.pose == Pose::Roll {
            (f.phase * PI).sin()
        } else {
            0.
        };
        let wobble = if f.pose == Pose::Dizzy {
            (a * 2.).sin()
        } else {
            0.
        };
        let walk = f.stride;
        let run = f.pose == Pose::Run;
        let stride = walk * if run { 9. } else { 6. };
        let bob = 0.8 * sin * (1. - walk) - cos * cos * stride * 0.4 - lift * 3.;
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
        if f.pose == Pose::Sleep {
            self.sleeping(f, bob);
            return;
        }
        if f.pose == Pose::Roll {
            let zoom = 1. - 0.20 * (roll * 2.6).min(1.);
            self.t = base
                .pre_translate(50., 50. - roll * 6.)
                .pre_rotate(f.phase * 360.)
                .pre_scale(zoom, zoom)
                .pre_translate(-50., -50.);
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
        let rear_view = c < 0.;
        if !rear_view {
            self.tail(f, rump, bob, (roll * 3.).min(1.));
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
            Leg {
                hip,
                foot,
                front,
                depth: z,
                side,
            }
        });
        legs.sort_by(|a, b| a.depth.total_cmp(&b.depth));
        let swat_side = if s < 0. { -1. } else { 1. };
        let side = (s * 1.7).clamp(-1., 1.);
        let mut raised = None;
        let mut painted = false;
        for leg in &legs {
            if !painted && leg.depth >= 0. {
                self.torso(chest, rump, walk);
                painted = true;
            }
            if leg.front && leg.side == swat_side && lift > 0.01 {
                raised = Some(leg.hip);
            } else {
                self.leg(leg);
            }
        }

        let hx = 50. + s * (5.5 + 11. * walk) + f.head_yaw.sin() * 2.5 + wobble * 3.;
        let back = (-c).max(0.) * walk;
        let hy =
            40. + 5. * walk + c * walk * 5.5 - 3. * back + bob * 0.82 - lift + 2. * wobble.abs();
        let tilt = sin * 2.2 * (1. - walk) + cos * walk * 2.8 + wobble * 11. - lift * side * 8.;
        let scale = 1. - 0.10 * back;
        self.t = stage
            .pre_translate(hx, hy)
            .pre_rotate(tilt)
            .pre_scale(scale, scale);
        self.head(f, false);
        self.t = stage;
        if rear_view {
            self.tail(f, rump, bob, (roll * 3.).min(1.));
        }
        if let Some((x, y)) = raised {
            self.swat((x + 5.3 * c * (side - swat_side), y), lift, side);
        }
        if f.pose == Pose::Dizzy {
            for i in 0..3 {
                let t = a + i as f32 * TAU / 3.;
                self.star((50. + 30. * t.cos(), 11. + t.sin() * 4.), 3.8);
            }
        }
    }
}
