//! Four fixed cameras, each driven by a separate simulated pointer.
//! cargo run --quiet --locked --release --example reactions | ffmpeg -f rawvideo -pixel_format rgb24 -video_size 640x160 -framerate 20 -i - -filter_complex "split[a][b];[a]palettegen=max_colors=128[p];[b][p]paletteuse=dither=none" -loop 0 reactions.gif
use mouse_point::{
    art::render,
    motion::{Bounds, Cat, Point, PointerInput, Pose},
};
use std::io::{self, Write};

const SIDE: usize = 160;
const FRAMES: i32 = 125; // Five complete 1.25 s tail circles at 20 fps.
const ORIGIN: Point = Point { x: 500., y: 232. };
// Shake near the bottom edge, keeping the cat seated in the same spot
// while the pointer moves up and down beside it.
const BOUNDS: Bounds = Bounds {
    left: 0.,
    right: 1000.,
    top: 0.,
    bottom: 310.,
};

fn pointer(lane: usize, n: i32) -> Point {
    let shake = |start: i32, spacing: i32| {
        let t = n - start;
        (0..6 * spacing).contains(&t) && (t / spacing) % 2 == 0
    };
    let dy = match lane {
        1 if n == 90 => 16., // Wake after a short nap.
        2 if shake(10, 3) => 160.,
        3 if shake(55, 2) => 720.,
        // Keep the last two cats awake between demonstrations.
        2 if n == 79 => 5.,
        3 if n == 120 => 5.,
        _ => 0.,
    };
    Point {
        y: ORIGIN.y + dy,
        ..ORIGIN
    }
}

fn main() -> io::Result<()> {
    let mut cats = [(); 4].map(|_| Cat::new(ORIGIN));
    let mut pixels = vec![0; SIDE * SIDE * 4];
    let mut rgb = vec![0; SIDE * SIDE * 3 * cats.len()];
    let mut out = io::stdout().lock();
    let mut seen = [false; 6];
    // Run a full lap first so the sleep timer and gestures cross the seam.
    for i in -FRAMES..FRAMES {
        for (lane, cat) in cats.iter_mut().enumerate() {
            let input = PointerInput {
                busy: lane == 0,
                ..Default::default()
            };
            let frame = cat.step_with_input(
                0.05,
                pointer(lane, i.rem_euclid(FRAMES)),
                BOUNDS,
                SIDE as f32,
                input,
            );
            if i < 0 {
                continue;
            }
            match (lane, frame.pose) {
                (0, Pose::Busy) => seen[0] = true,
                (1, Pose::Stretch) => seen[1] = true,
                (1, Pose::Sleep) => seen[2] = true,
                (1, Pose::Wake) => seen[3] = true,
                (2, Pose::Purr) => seen[4] = true,
                (3, Pose::Dizzy) => seen[5] = true,
                (_, Pose::Idle) => {}
                _ => panic!("unexpected {:?} in lane {lane} at frame {i}", frame.pose),
            }
            render(&mut pixels, SIDE as u32, frame, false);
            for (y, row) in pixels.as_chunks::<{ SIDE * 4 }>().0.iter().enumerate() {
                let offset = (y * 4 + lane) * SIDE * 3;
                let dst = &mut rgb[offset..offset + SIDE * 3];
                for (&[b, g, r, a], pixel) in row
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(dst.as_chunks_mut::<3>().0)
                {
                    let mix = |v: u8, bg: u16| v + ((u16::from(255 - a) * bg + 127) / 255) as u8;
                    pixel.copy_from_slice(&[mix(r, 249), mix(g, 245), mix(b, 235)]);
                }
            }
        }
        if i >= 0 {
            out.write_all(&rgb)?;
        }
    }
    assert!(seen.into_iter().all(|s| s), "missing reaction: {seen:?}");
    Ok(())
}
