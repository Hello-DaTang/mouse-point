//! Time-based movement in physical desktop coordinates. No window handles or clocks here.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    fn delta(self, from: Self) -> Self {
        Self {
            x: self.x - from.x,
            y: self.y - from.y,
        }
    }

    fn length(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
}

/// Legal positions of the *center* of the cat on the current monitor.
#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}

impl Bounds {
    fn constrain(self, p: Point) -> Point {
        Point {
            x: p.x.clamp(self.left, self.right),
            y: p.y.clamp(self.top, self.bottom),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pose {
    Idle,
    Walk,
    Run,
    Pounce,
    Roll,
    Dizzy,
    Sleep,
}

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub center: Point,
    pub pose: Pose,
    pub facing_left: bool,
    /// One animation cycle, in [0, 1).
    pub phase: f32,
    /// Gaze relative to the head, from -1 (up) to 1 (down).
    pub look_y: f32,
}

/// Detect large, quick reversals in any direction. Comparing entire strokes
/// instead of consecutive samples keeps detection independent of polling rate.
#[derive(Default)]
struct Shake {
    anchor: Point,
    direction: Point,
    turns: u8,
    elapsed: f32,
}

impl Shake {
    fn update(&mut self, dt: f32, pointer: Point, size: f32) -> bool {
        self.elapsed += dt;
        let stroke = pointer.delta(self.anchor);
        let distance = stroke.length();
        if distance < 0.7 * size {
            return false;
        }
        self.anchor = pointer;
        let direction = Point {
            x: stroke.x / distance,
            y: stroke.y / distance,
        };
        let dot = direction.x * self.direction.x + direction.y * self.direction.y;
        self.direction = direction;
        if self.elapsed > 0.24 || dot.abs() < 0.5 {
            self.turns = 0;
            self.elapsed = 0.0;
        } else if dot < 0.0 {
            self.turns += 1;
            self.elapsed = 0.0;
        }
        if self.turns == 4 {
            self.turns = 0;
            return true;
        }
        false
    }
}

pub struct Cat {
    frame: Frame,
    velocity: Point,
    pointer: Point,
    quiet: f32,
    shake: Shake,
    placed: bool,
    sit_right: bool,
}

impl Cat {
    pub fn new(pointer: Point) -> Self {
        Self {
            frame: Frame {
                center: pointer,
                pose: Pose::Idle,
                facing_left: false,
                phase: 0.0,
                look_y: 0.0,
            },
            velocity: Point::default(),
            pointer,
            quiet: 0.0,
            shake: Shake::default(),
            placed: false,
            sit_right: false,
        }
    }

    /// Advance by `dt` seconds. `click` and `scroll` are events, not held states.
    pub fn step(
        &mut self,
        dt: f32,
        pointer: Point,
        bounds: Bounds,
        size: f32,
        click: bool,
        scroll: bool,
    ) -> Frame {
        // Drop stale time after a suspended session or an open tray menu.
        let dt = dt.clamp(0.0, 0.3);
        let size = size.max(1.0);
        let delta = pointer.delta(self.pointer);
        let moved = delta.length() >= size * 0.025;
        if moved {
            self.pointer = pointer;
        }
        self.quiet = if moved || click || scroll {
            0.0
        } else {
            self.quiet + dt
        };
        self.follow(dt, bounds, size, if moved { delta.x } else { 0.0 });
        let shake = self.shake.update(dt, self.pointer, size);
        self.animate(dt, self.velocity.length() / size, click, scroll, shake);
        self.frame
    }

    fn follow(&mut self, dt: f32, bounds: Bounds, size: f32, pointer_dx: f32) {
        let p = self.pointer;
        let f = &mut self.frame;
        let distance = p.delta(f.center);
        let relocate = !self.placed || bounds.constrain(f.center) != f.center;

        // Leave room for the arrow and text. Change sides only after the
        // pointer crosses the cat, or when forced by the edge of the monitor.
        if p.x - bounds.left < size * 0.55 {
            self.sit_right = true;
        } else if bounds.right - p.x < size * 0.55 {
            self.sit_right = false;
        } else if distance.x.abs() > size * 0.15 {
            self.sit_right = distance.x < 0.0;
        }
        let mut target = bounds.constrain(Point {
            x: p.x + size * if self.sit_right { 0.62 } else { -0.62 },
            y: p.y + size * 0.54,
        });

        if relocate {
            self.placed = true;
            f.center = target;
            self.velocity = Point::default();
            self.shake = Shake {
                anchor: p,
                ..Shake::default()
            };
        } else {
            // Exact critically damped spring solution for a fixed target.
            // The same elapsed time yields the same motion at 30 and 60 Hz.
            const W: f32 = 20.0;
            // Changing sides moves the target across the pointer. While
            // chasing, coast rather than briefly running backwards. The
            // goal x + v/W gives a zero slope and decays velocity smoothly.
            let vx = self.velocity.x;
            if pointer_dx * vx > 0.0 && distance.x * vx > 0.0 {
                let coast = f.center.x + vx / W;
                if (coast - target.x) * vx > 0.0 {
                    target.x = coast;
                }
            }
            let decay = (-W * dt).exp();
            let spring = |x: &mut f32, v: &mut f32, goal: f32| {
                let error = *x - goal;
                let slope = *v + W * error;
                *x = goal + (error + slope * dt) * decay;
                *v = (*v - W * slope * dt) * decay;
            };
            spring(&mut f.center.x, &mut self.velocity.x, target.x);
            spring(&mut f.center.y, &mut self.velocity.y, target.y);
            f.center = bounds.constrain(f.center);
        }
        // Face the direction of travel even when slowly backing away from
        // the pointer. Turn back to watch it once stationary.
        if self.velocity.x.abs() > size * 0.32 {
            f.facing_left = self.velocity.x < 0.0;
        } else if self.velocity.x.abs() < size * 0.12 {
            f.facing_left = self.sit_right;
        }
        let gaze = ((p.y - f.center.y) / size * 1.5).clamp(-1.0, 1.0);
        f.look_y += (gaze - f.look_y) * (1.0 - (-14.0 * dt).exp());
    }

    fn animate(&mut self, dt: f32, speed: f32, click: bool, scroll: bool, shake: bool) {
        use Pose::*;
        let f = &mut self.frame;
        let duration = match f.pose {
            Pounce => 0.32,
            Roll => 0.58,
            Dizzy => 1.35,
            _ => 0.0,
        };
        // Finish one-shot reactions even if a wheel keeps sending events.
        if duration > 0.0 {
            f.phase += dt / duration;
            if f.phase < 1.0 {
                return;
            }
            f.phase = 0.0;
        }
        let next = if shake {
            Dizzy
        } else if scroll {
            Roll
        } else if click {
            Pounce
        } else if speed > 6.5 || (f.pose == Run && speed > 5.0) {
            Run
        } else if speed > 0.35 || (f.pose == Walk && speed > 0.2) {
            Walk
        } else if self.quiet >= 5.0 {
            Sleep
        } else {
            Idle
        };
        if next != f.pose && !matches!((f.pose, next), (Walk, Run) | (Run, Walk)) {
            f.phase = 0.0;
        }
        f.pose = next;
        let hz = match next {
            Walk => (speed * 0.7).clamp(1.2, 3.5),
            Run => (speed * 0.5).clamp(3.5, 5.5),
            Idle => 0.32,
            Sleep => 0.25,
            _ => 0.0,
        };
        f.phase = (f.phase + dt * hz).fract();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Bounds = Bounds {
        left: 40.0,
        right: 1880.0,
        top: 40.0,
        bottom: 1040.0,
    };
    const START: Point = Point { x: 480.0, y: 360.0 };

    fn tick(cat: &mut Cat, p: Point) -> Frame {
        cat.step(1.0 / 60.0, p, SCREEN, 80.0, false, false)
    }

    #[test]
    fn settles_beside_the_pointer_at_different_frame_rates() {
        let goal = Point { x: 980.0, y: 610.0 };
        let advance = |fps| {
            let mut cat = Cat::new(START);
            let initial = tick(&mut cat, START);
            let mut f = initial;
            for _ in 0..fps / 10 {
                f = cat.step(1.0 / fps as f32, goal, SCREEN, 80.0, false, false);
            }
            assert_eq!(f.pose, Pose::Run);
            assert!(initial.center.x < f.center.x && f.center.x < goal.x);
            for _ in 0..60 {
                tick(&mut cat, goal);
            }
            let rest = tick(&mut cat, goal);
            assert_eq!(rest.pose, Pose::Idle);
            assert!(rest.center.x < goal.x - 40.0 && rest.center.y > goal.y);
            assert!(rest.look_y < 0.0);
            f.center
        };
        assert!(advance(30).delta(advance(60)).length() < 0.01);
    }

    #[test]
    fn corners_and_negative_monitor_coordinates() {
        let mut cat = Cat::new(START);
        tick(&mut cat, START);
        let left = Bounds {
            left: -1880.0,
            right: -40.0,
            ..SCREEN
        };
        let f = cat.step(
            0.016,
            Point {
                x: -1920.0,
                y: 1079.0,
            },
            left,
            80.0,
            false,
            false,
        );
        assert!(f.facing_left && f.center.x >= left.left && f.center.x < left.right);
        assert_eq!(f.center.y, left.bottom);
        let f = tick(&mut cat, Point { x: 1919.0, y: 0.0 });
        assert!(!f.facing_left && f.center.x <= SCREEN.right && f.center.y >= SCREEN.top);
    }

    #[test]
    fn walks_forward_then_turns_to_watch_the_pointer() {
        let mut cat = Cat::new(START);
        let mut f = tick(&mut cat, START);
        let mut p = START;
        for _ in 0..30 {
            p.x -= 2.0;
            f = tick(&mut cat, p);
        }
        assert_eq!(f.pose, Pose::Walk);
        assert!(f.facing_left);
        for _ in 0..60 {
            f = tick(&mut cat, p);
        }
        assert!(!f.facing_left && f.center.x < p.x);
    }

    #[test]
    fn crossing_the_cat_does_not_reverse_its_stride() {
        for (start, direction) in [(70.0, 1.0), (1850.0, -1.0)] {
            let mut p = Point { x: start, ..START };
            let mut cat = Cat::new(p);
            let mut x = tick(&mut cat, p).center.x;
            for n in 1..=15 {
                let t = n as f32 / 15.0;
                p.x = start + direction * 285.0 * t * t * (3.0 - 2.0 * t);
                let f = cat.step(0.04, p, SCREEN, 80.0, false, false);
                assert!((f.center.x - x) * direction >= 0.0);
                assert_eq!(f.facing_left, direction < 0.0);
                x = f.center.x;
            }
        }
    }

    #[test]
    fn sleeps_through_jitter_and_wakes_on_input() {
        let mut cat = Cat::new(START);
        for i in 0..320 {
            tick(
                &mut cat,
                Point {
                    x: START.x + (i % 2) as f32,
                    ..START
                },
            );
        }
        assert_eq!(tick(&mut cat, START).pose, Pose::Sleep);
        for pose in [Pose::Pounce, Pose::Roll] {
            let f = cat.step(
                0.016,
                START,
                SCREEN,
                80.0,
                pose == Pose::Pounce,
                pose == Pose::Roll,
            );
            assert_eq!((f.pose, f.phase), (pose, 0.0));
            assert!(tick(&mut cat, START).phase > 0.0);
            for _ in 0..40 {
                tick(&mut cat, START);
            }
            assert_eq!(tick(&mut cat, START).pose, Pose::Idle);
        }
    }

    #[test]
    fn only_rapid_reversals_cause_dizziness() {
        for (wait, expected) in [(4, true), (20, false)] {
            let mut cat = Cat::new(START);
            tick(&mut cat, START);
            for i in 0..5 {
                let y = START.y + if i % 2 == 0 { 80.0 } else { 0.0 };
                for _ in 0..wait {
                    tick(&mut cat, Point { y, ..START });
                }
            }
            assert_eq!(cat.frame.pose == Pose::Dizzy, expected);
            for _ in 0..90 {
                tick(&mut cat, START);
            }
            assert_eq!(tick(&mut cat, START).pose, Pose::Idle);
        }
    }
}
