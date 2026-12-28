//! Time-based movement in physical desktop coordinates. No window handles or clocks here.

use std::f32::consts::{PI, TAU};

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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Paw {
    #[default]
    Left,
    Right,
    Both,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub center: Point,
    pub pose: Pose,
    pub paw: Paw,
    /// Rotation direction fixed when a roll starts, even across a pointer reversal.
    pub roll_sign: f32,
    /// Radians from screen down (towards the viewer), positive towards the right.
    pub yaw: f32,
    /// Independent head and trailing spine angles in the same coordinate system.
    pub head_yaw: f32,
    pub tail_yaw: f32,
    /// Blend between the seated (0) and moving (1) stance.
    pub stride: f32,
    /// One animation cycle, in [0, 1).
    pub phase: f32,
    /// Gaze relative to the head, from -1 (up) to 1 (down).
    pub look_y: f32,
}

/// Clicks and wheel ticks are events. Held and busy are current states.
#[derive(Clone, Copy, Debug, Default)]
pub struct PointerInput {
    pub paw: Paw,
    pub pressed: bool,
    pub held: bool,
    pub scroll: bool,
    pub busy: bool,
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
    turning: bool,
    roll_queued: bool,
    lifting_again: bool,
}

impl Cat {
    pub fn new(pointer: Point) -> Self {
        Self {
            frame: Frame {
                center: pointer,
                pose: Pose::Idle,
                paw: Paw::Left,
                roll_sign: 1.,
                yaw: 0.0,
                head_yaw: 0.0,
                tail_yaw: 0.0,
                stride: 0.0,
                phase: 0.0,
                look_y: 0.0,
            },
            velocity: Point::default(),
            pointer,
            quiet: 0.0,
            shake: Shake::default(),
            placed: false,
            sit_right: false,
            turning: false,
            roll_queued: false,
            lifting_again: false,
        }
    }

    /// Keep rendering at movement speed until the cat finishes turning and sitting.
    pub fn is_turning(&self) -> bool {
        self.turning || (self.frame.pose == Pose::Idle && self.frame.stride > 0.0)
    }

    /// Advance by `dt` seconds with discrete click and wheel events.
    pub fn step(
        &mut self,
        dt: f32,
        pointer: Point,
        bounds: Bounds,
        size: f32,
        click: bool,
        scroll: bool,
    ) -> Frame {
        self.step_with_input(
            dt,
            pointer,
            bounds,
            size,
            PointerInput {
                pressed: click,
                scroll,
                ..Default::default()
            },
        )
    }

    pub fn step_with_input(
        &mut self,
        dt: f32,
        pointer: Point,
        bounds: Bounds,
        size: f32,
        input: PointerInput,
    ) -> Frame {
        // Drop stale time after a suspended session or an open tray menu.
        let dt = dt.clamp(0.0, 0.3);
        let size = size.max(1.0);
        let delta = pointer.delta(self.pointer);
        let moved = delta.length() >= size * 0.025;
        if moved {
            self.pointer = pointer;
        }
        self.quiet = if moved || input.pressed || input.held || input.scroll || input.busy {
            0.0
        } else {
            self.quiet + dt
        };
        let relocate = !self.placed || bounds.constrain(self.frame.center) != self.frame.center;
        self.follow(
            dt,
            bounds,
            size,
            if moved { delta.x } else { 0.0 },
            relocate,
        );
        let shake = self.shake.update(dt, self.pointer, size);
        self.animate(dt, self.velocity.length() / size, input, shake);
        let f = &mut self.frame;
        f.stride = match f.pose {
            Pose::Walk | Pose::Run => (f.stride + 10.0 * dt).min(1.0),
            // Decrease the square root linearly for a soft landing in 1/8 s.
            Pose::Idle if !relocate => (f.stride.sqrt() - 8.0 * dt).max(0.0).powi(2),
            _ => 0.0,
        };
        self.turn(dt, relocate);
        self.frame
    }

    fn follow(&mut self, dt: f32, bounds: Bounds, size: f32, pointer_dx: f32, relocate: bool) {
        let p = self.pointer;
        let f = &mut self.frame;
        let distance = p.delta(f.center);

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
        let gaze = ((p.y - f.center.y) / size * 1.5).clamp(-1.0, 1.0);
        f.look_y += (gaze - f.look_y) * (1.0 - (-14.0 * dt).exp());
    }

    fn turn(&mut self, dt: f32, relocate: bool) {
        let f = &mut self.frame;
        let (yaw, head) = if matches!(f.pose, Pose::Walk | Pose::Run) {
            // Orient the feet along the spring's actual travel. In profile the
            // face turns slightly towards us, with no bias when going straight up.
            let direction = self.velocity.x.atan2(self.velocity.y);
            (direction, direction - 0.36 * direction.sin())
        } else {
            // Watch the pointer in three-quarter view, including during a swat.
            let side = if self.sit_right { -1.0 } else { 1.0 };
            (0.8 * side, 0.46 * side)
        };
        if relocate {
            f.yaw = yaw;
            f.head_yaw = head;
            f.tail_yaw = yaw;
            self.turning = false;
            return;
        }

        // Keep all three joints on the same arc at the -pi/pi seam. For an
        // exact left/right reversal prefer turning through the front.
        let delta = yaw - f.yaw;
        if delta.abs() > PI + 0.001 {
            let shift = TAU.copysign(delta);
            f.yaw += shift;
            f.head_yaw += shift;
            f.tail_yaw += shift;
        }
        let approach = |from: f32, to: f32, gain: f32, rate: f32| {
            let error = to - from;
            if error.abs() < 0.001 {
                return to;
            }
            let step = error * (1.0 - (-gain * dt).exp());
            from + step.clamp(-rate * dt, rate * dt)
        };
        // Lead with the head and let the tail follow the hips. Bound the
        // relative angles even when rapidly reversing direction mid-turn.
        f.yaw = approach(f.yaw, yaw, 17.0, 16.0);
        f.head_yaw = approach(f.head_yaw, head, 25.0, 23.0).clamp(f.yaw - 0.75, f.yaw + 0.75);
        f.tail_yaw = approach(f.tail_yaw, f.yaw, 10.0, 16.0).clamp(f.yaw - 0.8, f.yaw + 0.8);
        self.turning = (yaw - f.yaw).abs() > 0.02
            || (head - f.head_yaw).abs() > 0.02
            || (yaw - f.tail_yaw).abs() > 0.02;
    }

    fn animate(&mut self, dt: f32, speed: f32, input: PointerInput, shake: bool) {
        use Pose::*;
        const RAISE: f32 = 0.16;
        const STRIKE: f32 = 0.24;
        let f = &mut self.frame;
        // The way up and the strike have different paths. A second tap
        // during the strike retraces it, so the paw stays on the same arc.
        if input.held || input.pressed {
            self.roll_queued = false;
            if f.pose != Pounce || f.paw != input.paw {
                self.lifting_again = false;
                f.phase = 0.;
                f.paw = input.paw;
                f.pose = Pounce;
                return;
            }
            self.lifting_again = f.phase > 0.5;
            if !self.lifting_again {
                f.phase = (f.phase + 0.5 * dt / RAISE).min(0.5);
                return;
            }
        }
        if self.lifting_again {
            f.phase = (f.phase - 0.5 * dt / RAISE).max(0.5);
            self.lifting_again = f.phase > 0.5;
            return;
        }
        // Loop at a gentler pace while Windows is busy. Retain the fractional
        // part across frames, then finish the current turn when the cursor clears.
        if f.pose == Roll && input.busy {
            self.roll_queued = false;
            f.phase = (f.phase + dt / 0.8).fract();
            return;
        }
        // A burst of wheel events buys at most one extra turn. Store no
        // wheel input while the paws are busy, and cancel on a click.
        if f.pose == Roll && input.scroll {
            self.roll_queued = true;
        }
        let mut elapsed = dt;
        if f.pose == Pounce && f.phase < 0.5 {
            let remaining = (1.0 - 2.0 * f.phase) * RAISE;
            if dt < remaining {
                f.phase += 0.5 * dt / RAISE;
                return;
            }
            // A quick tap can cross the peak between two animation frames.
            f.phase = 0.5;
            elapsed -= remaining;
        }
        let duration = match f.pose {
            Pounce => 2.0 * STRIKE,
            Roll => 0.64,
            Dizzy if !input.busy => 1.35,
            _ => 0.0,
        };
        // Finish one-shot reactions even if a wheel keeps sending events.
        if duration > 0.0 {
            f.phase += elapsed / duration;
            if f.phase < 1.0 {
                return;
            }
            if f.pose == Roll && self.roll_queued {
                self.roll_queued = false;
                f.phase = f.phase.fract();
                return;
            }
            f.phase = 0.0;
        }
        let next = if input.busy || input.scroll {
            f.roll_sign = if self.sit_right { -1. } else { 1. };
            Roll
        } else if shake {
            Dizzy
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

    const HOLD: PointerInput = PointerInput {
        paw: Paw::Left,
        pressed: false,
        held: true,
        scroll: false,
        busy: false,
    };

    const BUSY: PointerInput = PointerInput {
        paw: Paw::Left,
        pressed: false,
        held: false,
        scroll: false,
        busy: true,
    };

    #[test]
    fn tap_and_hold_both_keep_the_selected_paw_until_landing() {
        for paw in [Paw::Left, Paw::Right, Paw::Both] {
            for held in [false, true] {
                let mut cat = Cat::new(START);
                let press = PointerInput {
                    paw,
                    pressed: true,
                    held,
                    ..Default::default()
                };
                cat.step_with_input(0.01, START, SCREEN, 80., press);
                let sustain = PointerInput {
                    paw,
                    held,
                    ..Default::default()
                };
                let f = cat.step_with_input(0.16, START, SCREEN, 80., sustain);
                assert_eq!((f.pose, f.paw, f.phase), (Pose::Pounce, paw, 0.5));
                if held {
                    let mut p = START;
                    p.x -= 320.;
                    for _ in 0..30 {
                        let f = cat.step_with_input(0.04, p, SCREEN, 80., sustain);
                        assert_eq!((f.pose, f.paw, f.phase), (Pose::Pounce, paw, 0.5));
                    }
                }
                let strike = cat.step(0.12, cat.pointer, SCREEN, 80., false, false);
                assert_eq!(
                    (strike.pose, strike.paw, strike.phase),
                    (Pose::Pounce, paw, 0.75)
                );
                assert_eq!(
                    cat.step(0.12, cat.pointer, SCREEN, 80., false, false).pose,
                    Pose::Idle
                );
            }
        }
    }

    #[test]
    fn wheel_burst_queues_only_one_extra_roll_and_keeps_its_direction() {
        let mut cat = Cat::new(START);
        let first = cat.step(0.02, START, SCREEN, 80., false, true);
        assert_eq!(first.pose, Pose::Roll);
        let target = Point {
            x: START.x - 300.,
            ..START
        };
        let mut phase = 0.;
        let mut repeats = 0;
        for i in 0..31 {
            let f = cat.step(0.04, target, SCREEN, 80., false, i < 12);
            assert_eq!(f.pose, Pose::Roll);
            assert_eq!(f.roll_sign, first.roll_sign);
            if f.phase < phase {
                repeats += 1;
            }
            phase = f.phase;
        }
        assert_eq!(repeats, 1);
        assert_eq!(
            cat.step(0.08, target, SCREEN, 80., false, false).pose,
            Pose::Idle
        );
        let next = cat.step(0.04, target, SCREEN, 80., false, true);
        assert_eq!(next.roll_sign, -first.roll_sign);
    }

    #[test]
    fn a_click_cancels_the_queued_roll() {
        let mut cat = Cat::new(START);
        for _ in 0..2 {
            cat.step(0.04, START, SCREEN, 80., false, true);
        }
        let press = cat.step(0.04, START, SCREEN, 80., true, false);
        assert_eq!(press.pose, Pose::Pounce);
        for _ in 0..30 {
            assert_ne!(tick(&mut cat, START).pose, Pose::Roll);
        }
        cat.step(0.04, START, SCREEN, 80., false, true);
        for _ in 0..41 {
            tick(&mut cat, START);
        }
        assert_eq!(cat.frame.pose, Pose::Idle);
    }

    #[test]
    fn busy_cursor_wakes_the_cat_loops_and_finishes_upright() {
        let mut cat = Cat::new(START);
        for _ in 0..24 {
            cat.step(0.25, START, SCREEN, 80., false, false);
        }
        assert_eq!(cat.frame.pose, Pose::Sleep);
        let mut phase = cat.step_with_input(0.25, START, SCREEN, 80., BUSY).phase;
        assert_eq!(phase, 0.);
        let mut turns = 0;
        for _ in 0..170 {
            let f = cat.step_with_input(0.04, START, SCREEN, 80., BUSY);
            assert_eq!(f.pose, Pose::Roll);
            if f.phase < phase {
                turns += 1;
            }
            phase = f.phase;
        }
        assert_eq!(turns, 8);
        let finish = tick(&mut cat, START);
        assert!(finish.pose == Pose::Roll && finish.phase > phase);
        for _ in 0..40 {
            tick(&mut cat, START);
        }
        assert_eq!(cat.frame.pose, Pose::Idle);
    }

    #[test]
    fn hold_overrides_busy_until_the_paw_is_lowered() {
        let mut cat = Cat::new(START);
        let held = PointerInput { held: true, ..BUSY };
        cat.step_with_input(0.02, START, SCREEN, 80., BUSY);
        for _ in 0..30 {
            cat.step_with_input(0.04, START, SCREEN, 80., held);
        }
        assert_eq!((cat.frame.pose, cat.frame.phase), (Pose::Pounce, 0.5));
        let dropping = cat.step_with_input(0.12, START, SCREEN, 80., BUSY);
        assert_eq!((dropping.pose, dropping.phase), (Pose::Pounce, 0.75));
        let back = cat.step_with_input(0.12, START, SCREEN, 80., BUSY);
        assert_eq!((back.pose, back.phase), (Pose::Roll, 0.0));
    }

    #[test]
    fn hold_stays_at_the_peak_past_sleep_and_releases_smoothly() {
        for fps in [30, 60] {
            let dt = 1.0 / fps as f32;
            let mut cat = Cat::new(START);
            let mut last = 0.0;
            for n in 0..fps * 6 {
                let input = PointerInput {
                    pressed: n == 0,
                    ..HOLD
                };
                let f = cat.step_with_input(dt, START, SCREEN, 80., input);
                assert_eq!(f.pose, Pose::Pounce);
                assert!((last..=0.5).contains(&f.phase));
                if n as f32 * dt >= 0.17 {
                    assert_eq!(f.phase, 0.5);
                }
                last = f.phase;
            }
            let dropping = cat.step(dt, START, SCREEN, 80., false, false);
            assert_eq!(dropping.pose, Pose::Pounce);
            assert!(dropping.phase > 0.5 && dropping.phase < 1.);
            for _ in 0..fps / 4 {
                cat.step(dt, START, SCREEN, 80., false, false);
            }
            assert_eq!(cat.frame.pose, Pose::Idle);
        }
    }

    #[test]
    fn held_paw_follows_a_drag_and_takes_priority_over_the_wheel() {
        let mut cat = Cat::new(START);
        let roll = cat.step(0.016, START, SCREEN, 80., false, true);
        assert_eq!(roll.pose, Pose::Roll);
        cat.step_with_input(0.016, START, SCREEN, 80., HOLD);
        cat.step_with_input(0.16, START, SCREEN, 80., HOLD);
        let target = Point {
            x: START.x + 320.,
            ..START
        };
        for n in 0..60 {
            let input = PointerInput {
                scroll: n == 10,
                ..HOLD
            };
            let f = cat.step_with_input(1. / 60., target, SCREEN, 80., input);
            assert_eq!((f.pose, f.phase), (Pose::Pounce, 0.5));
        }
        assert!(cat.frame.center.x > roll.center.x + 300.);
    }

    #[test]
    fn short_click_completes_and_repress_reverses_the_descent() {
        let mut cat = Cat::new(START);
        cat.step(0.016, START, SCREEN, 80., true, false);
        let next = |cat: &mut Cat, dt| cat.step(dt, START, SCREEN, 80., false, false);
        for (dt, phase) in [(0.08, 0.25), (0.08, 0.5), (0.12, 0.75)] {
            let f = next(&mut cat, dt);
            assert_eq!((f.pose, f.phase), (Pose::Pounce, phase));
        }
        assert_eq!(next(&mut cat, 0.12).pose, Pose::Idle);
        cat.step_with_input(0.016, START, SCREEN, 80., HOLD);
        cat.step_with_input(0.16, START, SCREEN, 80., HOLD);
        assert_eq!(next(&mut cat, 0.12).phase, 0.75);
        let rising = cat.step_with_input(0.04, START, SCREEN, 80., HOLD);
        assert_eq!(rising.phase, 0.625);
        assert_eq!(
            cat.step_with_input(0.04, START, SCREEN, 80., HOLD).phase,
            0.5
        );
    }

    #[test]
    fn a_second_quick_tap_lifts_even_after_release() {
        let mut cat = Cat::new(START);
        cat.step_with_input(0.01, START, SCREEN, 80., HOLD);
        cat.step_with_input(0.16, START, SCREEN, 80., HOLD);
        assert_eq!(cat.step(0.12, START, SCREEN, 80., false, false).phase, 0.75);
        assert_eq!(cat.step(0.04, START, SCREEN, 80., true, false).phase, 0.625);
        assert_eq!(cat.step(0.04, START, SCREEN, 80., false, false).phase, 0.5);
        assert_eq!(cat.step(0.12, START, SCREEN, 80., false, false).phase, 0.75);
        assert_eq!(
            cat.step(0.12, START, SCREEN, 80., false, false).pose,
            Pose::Idle
        );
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
        assert!(f.yaw.sin() < 0.0 && f.center.x >= left.left && f.center.x < left.right);
        assert!(!cat.is_turning());
        assert_eq!(f.center.y, left.bottom);
        let f = tick(&mut cat, Point { x: 1919.0, y: 0.0 });
        assert!(f.yaw.sin() > 0.0 && f.center.x <= SCREEN.right && f.center.y >= SCREEN.top);
        assert!(!cat.is_turning());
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
        assert!(f.yaw.sin() < -0.99);
        let mut turning_at_rest = false;
        for _ in 0..60 {
            f = tick(&mut cat, p);
            turning_at_rest |= f.pose == Pose::Idle && cat.is_turning();
        }
        assert!(turning_at_rest && !cat.is_turning());
        assert!(f.yaw.sin() > 0.0 && f.center.x < p.x);
        assert!(f.head_yaw > 0.0 && f.head_yaw < f.yaw);
        assert!((f.yaw - f.tail_yaw).abs() < 0.01);
    }

    #[test]
    fn reversal_passes_through_the_front_head_first() {
        for fps in [30, 60] {
            let dt = 1.0 / fps as f32;
            let mut cat = Cat::new(START);
            let mut p = START;
            let mut f = tick(&mut cat, p);
            for _ in 0..fps / 2 {
                p.x += 240.0 * dt;
                f = cat.step(dt, p, SCREEN, 80.0, false, false);
            }
            assert!(f.yaw.sin() > 0.99);
            let mut front = false;
            for _ in 0..fps / 2 {
                p.x -= 240.0 * dt;
                let old = f;
                f = cat.step(dt, p, SCREEN, 80.0, false, false);
                assert!((f.yaw - old.yaw).abs() <= 16.01 * dt);
                if f.yaw.abs() < 0.3 {
                    assert!(f.head_yaw < f.yaw && f.yaw < f.tail_yaw);
                    front = true;
                }
            }
            assert!(front && f.yaw.sin() < -0.99);
        }
    }

    #[test]
    fn vertical_motion_shows_back_and_front() {
        let mut cat = Cat::new(START);
        let mut p = START;
        let mut f = tick(&mut cat, p);
        for direction in [-1., 1.] {
            for _ in 0..40 {
                p.y += direction * 5.0;
                f = tick(&mut cat, p);
            }
            assert!(f.yaw.cos() * direction > 0.99);
            assert!(f.head_yaw.cos() * direction > 0.99);
        }
    }

    #[test]
    fn standing_and_sitting_blend_at_both_frame_rates() {
        for fps in [30, 60] {
            let mut cat = Cat::new(START);
            let mut p = START;
            let dt = 1.0 / fps as f32;
            let mut f = tick(&mut cat, p);
            assert_eq!(f.stride, 0.);
            for n in 0..fps / 2 {
                p.x += 480. * dt;
                f = cat.step(dt, p, SCREEN, 80., false, false);
                if n == 0 {
                    assert!(f.stride > 0. && f.stride < 1.);
                }
            }
            assert_eq!(f.stride, 1.);
            let mut sitting = false;
            for _ in 0..fps {
                let last = f.stride;
                f = cat.step(dt, p, SCREEN, 80., false, false);
                assert!(f.stride <= last);
                if f.pose == Pose::Idle && f.stride > 0. {
                    assert!(cat.is_turning());
                    sitting = true;
                }
            }
            assert!(sitting && f.stride == 0. && !cat.is_turning());
        }
    }

    #[test]
    fn a_full_turn_keeps_all_joints_together_across_the_angle_seam() {
        let mut cat = Cat::new(START);
        cat.frame.pose = Pose::Run;
        for n in 0..=120 {
            let target = TAU * n as f32 / 120.0;
            cat.velocity = Point {
                x: target.sin(),
                y: target.cos(),
            };
            cat.turn(1.0 / 60.0, false);
            let f = cat.frame;
            assert!((target - f.yaw).cos() > 0.95);
            assert!((f.head_yaw - f.yaw).abs() < 0.75);
            assert!((f.tail_yaw - f.yaw).abs() < 0.8);
        }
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
                // Allow the initial turn away from the screen edge.
                if n >= 3 {
                    assert!(f.yaw.sin() * direction > 0.0);
                }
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
