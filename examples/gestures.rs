//! Interaction demo. Use the app’s motion and drawing code, fixed camera.
//! cargo run --release --example gestures | ffmpeg -f rawvideo -pixel_format rgb24 -video_size 576x192 -framerate 50 -i - -filter_complex "split[a][b];[a]palettegen=max_colors=128[p];[b][p]paletteuse=dither=none" -loop 0 gestures.gif
use mouse_point::{
    art::render,
    motion::{Bounds, Cat, Paw, Point, PointerInput},
};
use std::io::{self, Write};

fn main() -> io::Result<()> {
    const SIDE: usize = 192;
    let p = Point { x: 500., y: 300. };
    let bounds = Bounds {
        left: 0.,
        right: 1000.,
        top: 0.,
        bottom: 600.,
    };
    let mut cats = [Cat::new(p), Cat::new(p), Cat::new(p)];
    let mut pixels = vec![0; SIDE * SIDE * 4];
    let mut rgb = vec![0; SIDE * SIDE * 3 * 3];
    let mut out = io::stdout().lock();
    // Replay the final taps first to join the loop during a quiet moment.
    for i in -100..200_i32 {
        let n = i.rem_euclid(200);
        for (j, cat) in cats.iter_mut().enumerate() {
            let pressed = match j {
                0 => matches!(n, 12 | 72 | 132),
                1 => n == 35,
                _ => false,
            };
            let input = PointerInput {
                paw: match (j, n) {
                    (0, 72..132) => Paw::Right,
                    (0, 132..) => Paw::Both,
                    _ => Paw::Left,
                },
                pressed,
                held: j == 1 && (35..104).contains(&n),
                scroll: j == 2 && matches!(n, 22 | 89 | 143),
                busy: false,
            };
            let frame = cat.step_with_input(0.02, p, bounds, SIDE as f32, input);
            if i < 0 {
                continue;
            }
            render(&mut pixels, SIDE as u32, frame, false);
            for (y, row) in pixels.as_chunks::<{ SIDE * 4 }>().0.iter().enumerate() {
                let offset = (y * 3 + j) * SIDE * 3;
                for (&[b, g, r, a], dst) in row
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(rgb[offset..offset + SIDE * 3].as_chunks_mut::<3>().0)
                {
                    let mix = |v: u8, bg: u16| v + ((u16::from(255 - a) * bg + 127) / 255) as u8;
                    dst.copy_from_slice(&[mix(r, 249), mix(g, 245), mix(b, 235)]);
                }
            }
        }
        if i >= 0 {
            out.write_all(&rgb)?;
        }
    }
    Ok(())
}
