//! Recreate the README preview from the same movement and pixels used on Windows.
//! Run in Bash or PowerShell 7.4+ (binary stdout):
//! cargo run --quiet --release --example preview | ffmpeg -f rawvideo -pixel_format rgb24 -video_size 616x336 -framerate 25 -i - -filter_complex "split[a][b];[a]palettegen=stats_mode=diff:max_colors=128[p];[b][p]paletteuse=dither=none" -loop 0 preview.gif
use mouse_point::{
    art::render,
    motion::{Bounds, Cat, Point, PointerInput},
};
use std::io::{self, Write};
use tiny_skia::{FillRule, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};

const WIDTH: u32 = 616;
const HEIGHT: u32 = 336;
const SIDE: u32 = 152;
const FRAMES: i32 = 356;
const WARMUP: i32 = 110;
const DT: f32 = 1.0 / 25.0;
const CLICKS: [i32; 2] = [99, 188];
const HOLD: std::ops::Range<i32> = CLICKS[1]..219;
const BUSY: std::ops::Range<i32> = 140..176;

fn pointer(n: i32) -> Point {
    let ease = |start, end| {
        let u = ((n - start) as f32 / (end - start) as f32).clamp(0.0, 1.0);
        u * u * (3.0 - 2.0 * u)
    };
    // Stagger the horizontal and vertical turns to trace a broad oval.
    let x = 388. + 151. * ease(8, 29) - 350. * ease(29, 60) + 332. * ease(60, 96);
    let y =
        84. + 65. * ease(8, 18) - 131. * ease(18, 43) + 151. * ease(43, 77) - 100. * ease(77, 96);
    let dash = ease(110, 118);
    let return_to_center = ease(119, 132);
    let drag = ease(195, 208);
    let home = ease(223, 232);
    let settle = ease(232, 245);
    let wake = ease(328, 332);
    Point {
        x: x - 474. * dash + 169. * return_to_center - 146. * drag + 446. * home - 140. * settle
            + 12. * wake,
        y: y - 100. * dash * (1. - dash) + 46. * drag - 38. * home + 7. * wake,
    }
}

fn cursor(canvas: &mut Pixmap, p: Point, n: i32) {
    let at = Transform::from_translate(p.x, p.y);
    let mut paint = Paint::default();
    let mut stroke = Stroke {
        width: 2.6,
        line_join: LineJoin::Round,
        ..Stroke::default()
    };
    for start in CLICKS {
        let t = (n - start) as f32 / 9.0;
        if (0.0..1.0).contains(&t) {
            let ring = PathBuilder::from_circle(0., 0., 4.0 + t * 17.0).unwrap();
            paint.set_color_rgba8(238, 158, 39, (230.0 * (1.0 - t)) as u8);
            canvas.stroke_path(&ring, &paint, &stroke, at, None);
        }
    }
    if BUSY.contains(&n) {
        // Simulate Windows' background-work indicator next to the arrow.
        for i in 0..12 {
            let angle = std::f32::consts::TAU * (i as f32 / 12. + n as f32 * DT / 0.8);
            let dot =
                PathBuilder::from_circle(22. + angle.cos() * 7., angle.sin() * 7., 2.1).unwrap();
            paint.set_color_rgba8(4, 135, 185, 51 + i * 18);
            canvas.fill_path(&dot, &paint, FillRule::Winding, at, None);
        }
    }
    if HOLD.contains(&n) {
        let ring = PathBuilder::from_circle(0., 0., 10.).unwrap();
        paint.set_color_rgba8(238, 158, 39, 235);
        canvas.stroke_path(&ring, &paint, &stroke, at, None);
    }
    let mut path = PathBuilder::new();
    path.move_to(0., 0.);
    path.line_to(16., 13.);
    path.line_to(9., 13.);
    path.line_to(13., 21.);
    path.line_to(9., 23.);
    path.line_to(5., 15.);
    path.line_to(0., 20.);
    path.close();
    let arrow = path.finish().unwrap();
    stroke.width = 3.0;
    paint.set_color_rgba8(255, 255, 255, 255);
    canvas.stroke_path(&arrow, &paint, &stroke, at, None);
    paint.set_color_rgba8(29, 30, 45, 255);
    canvas.fill_path(&arrow, &paint, FillRule::Winding, at, None);
}

fn main() -> io::Result<()> {
    let mut out = io::stdout().lock();
    let half = (SIDE / 2) as f32;
    let bounds = Bounds {
        left: half,
        right: WIDTH as f32 - half,
        top: half,
        bottom: HEIGHT as f32 - half,
    };
    let mut bg = Pixmap::new(WIDTH, HEIGHT).unwrap();
    bg.fill(tiny_skia::Color::from_rgba8(249, 245, 235, 255));
    let mut sprite = Pixmap::new(SIDE, SIDE).unwrap();
    let mut cat = Cat::new(pointer(FRAMES - WARMUP));
    let mut rgb = vec![0; (WIDTH * HEIGHT * 3) as usize];
    // Replay the final turn, nap and wake-up first so the loop joins cleanly.
    for i in -WARMUP..FRAMES {
        let n = i.rem_euclid(FRAMES);
        let p = pointer(n);
        if n == 256 {
            // Shorten the idle wait, keeping the entire stretch.
            for _ in 0..11 {
                cat.step(0.25, p, bounds, SIDE as f32, false, false);
            }
        }
        let input = PointerInput {
            paw: Default::default(),
            pressed: CLICKS.contains(&n),
            held: HOLD.contains(&n),
            busy: BUSY.contains(&n),
            scroll: false,
        };
        let f = cat.step_with_input(DT, p, bounds, SIDE as f32, input);
        if i < 0 {
            continue;
        }
        render(sprite.data_mut(), SIDE, f, false);
        // Windows uses premultiplied BGRA, tiny-skia composites premultiplied RGBA.
        for pixel in sprite.data_mut().as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        let mut image = bg.clone();
        image.draw_pixmap(
            (f.center.x - half).round() as i32,
            (f.center.y - half).round() as i32,
            sprite.as_ref(),
            &Default::default(),
            Transform::identity(),
            None,
        );
        cursor(&mut image, p, n);
        for (dst, src) in rgb
            .as_chunks_mut::<3>()
            .0
            .iter_mut()
            .zip(image.data().as_chunks::<4>().0)
        {
            dst.copy_from_slice(&src[..3]);
        }
        out.write_all(&rgb)?;
    }
    Ok(())
}
