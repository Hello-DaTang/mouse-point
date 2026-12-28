//! Opt-in, paced Windows measurement. No input injection or cursor movement.
use super::*;
use mouse_point::motion::PointerInput;
use std::f32::consts::TAU;
use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};

fn cpu_seconds() -> f64 {
    let mut times = [FILETIME::default(); 4];
    let [start, end, kernel, user] = &mut times;
    unsafe {
        assert_ne!(
            GetProcessTimes(GetCurrentProcess(), start, end, kernel, user),
            0
        );
    }
    let ticks = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64;
    (ticks(*kernel) + ticks(*user)) as f64 / 10_000_000.
}

fn working_set_mib() -> f64 {
    let mut mem = PROCESS_MEMORY_COUNTERS::default();
    unsafe {
        assert_ne!(
            K32GetProcessMemoryInfo(
                GetCurrentProcess(),
                &mut mem,
                size_of::<PROCESS_MEMORY_COUNTERS>() as u32
            ),
            0
        );
    }
    mem.WorkingSetSize as f64 / 1048576.
}

#[test]
#[ignore = "opens an overlay and measures four paced workloads"]
fn measure_overlay() -> io::Result<()> {
    let window = Window::create()?;
    let timer = clock()?;
    let center = POINT { x: 300, y: 180 };
    let (side, bounds) = monitor(center, tray::MEDIUM)?;
    let mut surface = Surface::new(side)?;
    let origin = Point {
        x: center.x as f32,
        y: center.y as f32,
    };
    let mut cat = Cat::new(origin);
    let mut step = |p, dt, busy| {
        cat.step_with_input(
            dt,
            p,
            bounds,
            side as f32,
            PointerInput {
                busy,
                ..Default::default()
            },
        )
    };
    surface.present(window.0, step(origin, 0., false))?;
    window.show(true);
    for (fps, busy) in [(60u32, false), (30, false), (60, true), (4, false)] {
        if fps == 4 {
            for _ in 0..30 {
                step(origin, 0.2, false);
            }
        }
        let period = Duration::from_secs_f64(1. / fps as f64);
        let start = Instant::now();
        let cpu_start = cpu_seconds();
        let mut presented = 0;
        let mut previous = start;
        while start.elapsed() < Duration::from_secs(4) {
            let mut msg = MSG::default();
            unsafe {
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    if msg.message == WM_QUIT {
                        return Ok(());
                    }
                    DispatchMessageW(&msg);
                }
            }
            let now = Instant::now();
            let t = now.duration_since(start).as_secs_f32() * TAU;
            let pointer = if fps == 4 || busy {
                origin
            } else {
                Point {
                    x: origin.x + 184. * t.sin(),
                    y: origin.y + 72. * (t * 2.).cos(),
                }
            };
            let frame = step(pointer, now.duration_since(previous).as_secs_f32(), busy);
            if busy {
                assert_eq!(frame.pose, Pose::Busy);
            }
            previous = now;
            surface.present(window.0, frame)?;
            presented += 1;
            arm(timer.0, now + period)?;
            assert_eq!(unsafe { WaitForSingleObject(timer.0, 2000) }, WAIT_OBJECT_0);
        }
        let elapsed = start.elapsed().as_secs_f64();
        let cpu = 100. * (cpu_seconds() - cpu_start) / elapsed;
        println!(
            "overlay {side}px busy={busy} target={fps} fps={:.1} cpu_one_core={cpu:.2}% working_set={:.2}MiB",
            presented as f64 / elapsed,
            working_set_mib()
        );
    }
    Ok(())
}
