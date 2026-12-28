//! Close-up of one lap, with the camera following the cat.
//! cargo run --quiet --release --example turn | ffmpeg -f rawvideo -pixel_format rgb24 -video_size 256x256 -framerate 25 -i - -filter_complex "split[a][b];[a]palettegen=max_colors=128[p];[b][p]paletteuse=dither=none" -loop 0 turn.gif
use mouse_point::{
    art::render,
    motion::{Bounds, Cat, Point},
};
use std::{
    f32::consts::TAU,
    io::{self, Write},
};

fn main() -> io::Result<()> {
    const SIDE: u32 = 256;
    const FRAMES: i32 = 125;
    const STAGE: Bounds = Bounds {
        left: -2000.,
        right: 2000.,
        top: -2000.,
        bottom: 2000.,
    };
    let pointer = |n: i32| {
        let t = TAU * n as f32 / FRAMES as f32 + 0.16;
        // Ten walking cycles per lap at the current spring and stride rates.
        let radius = SIDE as f32 * 2.407;
        Point {
            x: -radius * t.cos(),
            y: radius * t.sin(),
        }
    };
    let mut cat = Cat::new(pointer(0));
    let mut output = io::stdout().lock();
    let mut pixels = vec![0; (SIDE * SIDE * 4) as usize];
    let mut rgb = Vec::with_capacity((SIDE * SIDE * 3) as usize);
    // Warm up the steering and gait before the first frame of the loop.
    for n in -FRAMES..FRAMES {
        let f = cat.step(0.04, pointer(n), STAGE, SIDE as f32, false, false);
        if n < 0 {
            continue;
        }
        render(&mut pixels, SIDE, f, false);
        rgb.clear();
        for &[b, g, r, a] in pixels.as_chunks::<4>().0 {
            let over = |v: u8, bg: u16| v + (((255 - a) as u16 * bg + 127) / 255) as u8;
            rgb.extend([over(r, 249), over(g, 245), over(b, 235)]);
        }
        output.write_all(&rgb)?;
    }
    Ok(())
}
