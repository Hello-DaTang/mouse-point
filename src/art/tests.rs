use super::*;
use crate::motion::{Paw, Point};
use std::f32::consts::PI;

#[test]
fn planted_paws_push_back_in_both_directions() {
    // Check the actual sprite, at both profile angles. At mid-step
    // only the two planted paws reach this row. The shadow is translucent.
    for pose in [Pose::Walk, Pose::Run] {
        for yaw in [-PI * 0.5, PI * 0.5] {
            let contacts = |phase| {
                let frame = Frame {
                    center: Point::default(),
                    paw: Paw::Left,
                    roll_sign: 1.,
                    pose,
                    yaw,
                    head_yaw: yaw,
                    tail_yaw: yaw,
                    stride: 1.,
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
                        if yaw < 0. { x1 > x0 } else { x1 < x0 },
                        "{pose:?} yaw={yaw} phase={mid}: {x0} -> {x1}"
                    );
                }
            }
        }
    }
}

#[test]
fn every_pose_draws_a_premultiplied_sprite_on_a_clear_background() {
    use Pose::*;
    for pose in [
        Idle, Walk, Run, Pounce, Roll, Busy, Purr, Dizzy, Stretch, Sleep, Wake,
    ] {
        let mut pixels = vec![255; 80 * 80 * 4];
        for n in 0..16 {
            let frame = Frame {
                center: Point::default(),
                paw: Paw::Left,
                roll_sign: 1.,
                pose,
                yaw: n as f32 * TAU / 16.,
                head_yaw: n as f32 * TAU / 16.,
                tail_yaw: n as f32 * TAU / 16.,
                stride: if matches!(pose, Walk | Run) { 1. } else { 0. },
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
                data.as_chunks::<80>().0.iter().enumerate().all(|(y, row)| {
                    if y == 0 || y == 79 {
                        row.iter().all(|p| p[3] == 0)
                    } else {
                        row[0][3] == 0 && row[79][3] == 0
                    }
                }),
                "clipped {pose:?}, {n}"
            );
            assert_eq!(data.last(), Some(&[0; 4]));
        }
    }
}

#[test]
fn eyes_turn_out_of_view_one_at_a_time() {
    let mut pixels = vec![0; 112 * 112 * 4];
    for (yaw, expected) in [(0., 2), (0.46, 2), (PI / 2., 1), (-PI / 2., 1), (PI, 0)] {
        let frame = Frame {
            center: Point::default(),
            paw: Paw::Left,
            roll_sign: 1.,
            pose: Pose::Walk,
            yaw,
            head_yaw: yaw,
            tail_yaw: yaw,
            stride: 1.,
            phase: 0.,
            look_y: 0.,
        };
        render(&mut pixels, 112, frame, false);
        // Count distinct columns of amber iris, ignoring the dark pupils.
        let mut columns = [false; 112];
        for (i, &[b, g, r, _]) in pixels.as_chunks::<4>().0.iter().enumerate() {
            columns[i % 112] |= r > 190 && g > 120 && b < 145;
        }
        let groups = columns.split(|x| !x).filter(|run| !run.is_empty()).count();
        assert_eq!(groups, expected, "head angle {yaw}");
    }
}

#[test]
fn left_right_and_middle_clicks_show_the_expected_pads() {
    for (paw, expected) in [
        (Paw::Left, [true, false]),
        (Paw::Right, [false, true]),
        (Paw::Both, [true, true]),
    ] {
        for yaw in [-0.8, 0.8] {
            let frame = Frame {
                center: Point::default(),
                paw,
                roll_sign: 1.,
                pose: Pose::Pounce,
                yaw,
                head_yaw: yaw,
                tail_yaw: yaw,
                stride: 0.,
                phase: 0.5,
                look_y: -0.8,
            };
            let mut pixels = vec![0; 80 * 80 * 4];
            render(&mut pixels, 80, frame, false);
            let mut sides = [false; 2];
            for (i, &[b, g, r, _]) in pixels.as_chunks::<4>().0.iter().enumerate() {
                // Pink pads are distinct from the amber eyes.
                if r > 200 && g < 200 && b > 130 {
                    sides[(i % 80) / 40] = true;
                }
            }
            assert_eq!(sides, expected, "{paw:?} yaw={yaw}");
        }
    }
}

#[test]
fn rolling_in_either_direction_keeps_ears_and_tail_inside() {
    let mut pixels = vec![0; 80 * 80 * 4];
    for sign in [-1., 1.] {
        for n in 0..32 {
            let frame = Frame {
                center: Point::default(),
                pose: Pose::Roll,
                paw: Paw::Left,
                roll_sign: sign,
                yaw: sign * 0.8,
                head_yaw: sign * 0.46,
                tail_yaw: sign * 0.8,
                stride: 0.,
                phase: n as f32 / 32.,
                look_y: -0.8,
            };
            render(&mut pixels, 80, frame, false);
            for (i, pixel) in pixels.as_chunks::<4>().0.iter().enumerate() {
                if matches!(i % 80, 0 | 79) || matches!(i / 80, 0 | 79) {
                    assert_eq!(pixel[3], 0, "sign={sign}, phase={n}");
                }
            }
        }
    }
}

#[test]
fn busy_tail_circles_on_both_sides_with_paws_planted() {
    let mut pixels = vec![0; 100 * 100 * 4];
    for sign in [-1., 1.] {
        let mut contact = None;
        for n in 0..32 {
            let phase = n as f32 / 32.;
            let frame = Frame {
                center: Point::default(),
                pose: Pose::Busy,
                paw: Paw::Left,
                roll_sign: sign,
                yaw: sign * 0.8,
                head_yaw: sign * 0.46,
                tail_yaw: sign * 0.8,
                stride: 0.,
                phase,
                look_y: -0.8,
            };
            render(&mut pixels, 100, frame, false);
            let data = pixels.as_chunks::<4>().0;
            let (s, c) = (phase * TAU).sin_cos();
            let x = (50. - sign * (30.5 - 11.6 * c)) as usize;
            let y = (39. + 11.6 * s) as usize;
            let [_, _, red, alpha] = data[y * 100 + x];
            assert!(red < 50 && alpha == 255, "missing tip at {x}, {y}");
            // Sample the paw silhouette at the floor, excluding the shadow.
            let row: Vec<_> = data[7930..7970].iter().map(|p| p[3] > 128).collect();
            assert!(row.iter().any(|&opaque| opaque));
            assert_eq!(contact.get_or_insert_with(|| row.clone()), &row);
        }
    }
}
