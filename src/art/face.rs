use super::reactions::ramp;
use super::*;

impl Brush<'_> {
    fn ear(&mut self, side: f32, yaw: f32, twitch: f32, folded: f32) {
        let (s, c) = yaw.sin_cos();
        // Offset the bases towards the back of the skull. In profile the
        // nearer ear slides down and forward, overlapping the far ear.
        let depth = -side * s;
        let base = 11.7 * side * c - 3.0 * s;
        let tip = 17.1 * side * c - 4.8 * s + 3.2 * side * s.abs() + twitch * side;
        let h = -30.5 + 10. * folded + 2.8 * depth + twitch.abs() * 0.5;
        let w = 7.6 + 1.0 * depth;
        let mut p = PathBuilder::new();
        p.move_to(base - w, -5.);
        p.cubic_to(base - w - 1.9, -12., tip - 3.0, h + 0.7, tip - 0.8, h);
        p.quad_to(tip, h - 0.4, tip + 0.9, h + 0.3);
        p.cubic_to(tip + 3.0, h + 1., base + w + 1.7, -12., base + w, -5.);
        p.close();
        let path = p.finish().unwrap();
        self.shade(&path, (tip - 1., h + 4.), 20., 0x31313d, 0x16161f);

        let opening = (c * 0.95 + depth * 0.43).clamp(0., 1.);
        if opening > 0.02 {
            let inner = base + 2. * s;
            let mut p = PathBuilder::new();
            p.move_to(inner - 5.3 * opening, -11.);
            p.quad_to(tip - 1.2 * opening, h + 4.8, tip + 0.5 * s, h + 5.);
            p.quad_to(tip + 1.6 * opening, h + 5., inner + 5.3 * opening, -11.);
            p.close();
            self.fill(&p.finish().unwrap(), 0x98606a, (118. * opening) as u8);
        }
    }

    fn eye(&mut self, f: Frame, side: f32, icon: bool) {
        // Anchor each eye to a longitude. As it passes the silhouette, its
        // visible width falls to zero. No direction flag or swapped sprite.
        let a = f.head_yaw + side * 0.52;
        let (s, c) = a.sin_cos();
        let visible = ((c - 0.07) * 2.2).clamp(0., 1.);
        if visible < 0.015 {
            return;
        }
        let k = (0.67 + 0.38 * c) * visible;
        let look = f.look_y.clamp(-1., 1.);
        let x = (18.3 - 3.0 * f.head_yaw.sin().abs()) * s;
        let y = 2.8 + 2.4 * look + 3.0 * (c - 0.87);
        let blink = match f.pose {
            Pose::Sleep => 1.,
            Pose::Wake => {
                ramp(f.phase, 0.36, 0.08).max(ramp(f.phase, 0.38, 0.48) * ramp(f.phase, 0.60, 0.5))
            }
            Pose::Stretch => ramp(f.phase, 0.1, 0.32),
            Pose::Dizzy => ramp(f.phase, 0.68, 0.76) * ramp(f.phase, 0.92, 0.79),
            Pose::Purr => ramp(f.phase, 0.00, 0.07) * ramp(f.phase, 0.99, 0.94),
            Pose::Busy => ramp(f.phase, 0.46, 0.58) * ramp(f.phase, 0.81, 0.67),
            Pose::Roll => ((0.4 - (f.phase - 0.5).abs()) * 10.).clamp(0., 1.),
            Pose::Idle if !icon => (1.6 - (f.phase - 0.49).abs() * 34.).clamp(0., 1.),
            _ => 0.,
        };
        if blink > 0.86 {
            let w = 4.5 * k;
            let arch = if matches!(f.pose, Pose::Purr | Pose::Busy) {
                -3.3
            } else {
                3.
            };
            self.line(
                &curve(
                    (x - w, y),
                    (x - w * 0.52, y + arch),
                    (x + w * 0.52, y + arch),
                    (x + w, y),
                ),
                1.55,
                0xffd882,
            );
        } else if f.pose == Pose::Dizzy && f.phase < 0.76 {
            for d in [1., -1.] {
                let w = 3.6 * k;
                self.line(
                    &curve((x - w, y - d * 3.6), (x, y), (x, y), (x + w, y + d * 3.6)),
                    2.1,
                    HONEY,
                );
            }
        } else {
            let saved = self.t;
            self.t = saved
                .pre_translate(x, y)
                .pre_scale(k, (1. - blink) * visible.sqrt());
            let r = if icon { 6.8 } else { 6.05 };
            self.dot((0., 0.), r + 0.78, r + 0.9, 0x0b090a);
            self.shade(
                &oval((0., 0.), r, r + 0.25),
                (-1., 4.),
                10.,
                0xffe484,
                0xf9a429,
            );
            let pupil = (f.head_yaw.sin() * 0.97, look * 0.87);
            self.dot(pupil, r - 1.78, r - 1.32, 0x08070b);
            self.dot((pupil.0 - 1.35, pupil.1 - 2.1), 1.32, 1.32, 0xfffdf4);
            self.dot((pupil.0 + 2., pupil.1 + 1.7), 0.54, 0.54, 0xffda8e);
            self.t = saved;
        }
    }

    pub(super) fn head(&mut self, f: Frame, icon: bool) {
        let s = f.head_yaw.sin();
        let twitch = if f.pose == Pose::Idle && !icon {
            (1. - (f.phase - 0.78).abs() * 17.).max(0.) * 2.4
        } else {
            0.
        };
        let folded = match f.pose {
            Pose::Roll => ((0.42 - (f.phase - 0.5).abs()) * 6.).clamp(0., 1.),
            Pose::Dizzy => ramp(f.phase, 0.23, 0.42) * ramp(f.phase, 0.96, 0.72) * 0.68,
            Pose::Stretch => ramp(f.phase, 0., 0.4) * ramp(f.phase, 1., 0.62) * 0.53,
            Pose::Wake => (TAU * f.phase * 2.).sin().abs() * ramp(f.phase, 0.6, 0.25) * 0.42,
            _ => 0.,
        };
        for d in [1., -1.] {
            self.ear(d, f.head_yaw, if d < 0. { twitch } else { 0. }, folded);
        }
        let saved = self.t;
        self.t = saved.pre_scale(1. - 0.10 * s * s, 1.);
        let mut p = PathBuilder::new();
        p.move_to(0., -17.);
        p.cubic_to(14., -17., 20.6, -11.5, 20.6, 0.);
        p.cubic_to(20.6, 10.9, 12.8 + 3. * s, 17.7, 2.8 * s, 17.7);
        p.cubic_to(-12.8 + 3. * s, 17.7, -20.6, 10.9, -20.6, 0.);
        p.cubic_to(-20.6, -11.5, -14., -17., 0., -17.);
        p.close();
        self.shade(&p.finish().unwrap(), (-7., -12.), 30., 0x30303b, 0x0f0f15);
        self.t = saved;
        for d in [1., -1.] {
            self.eye(f, d, icon);
        }
    }
}
