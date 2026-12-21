// A hidden window's frames are composed at the display's fixed rate, without
// G-SYNC. So CAP is below the display's rate, for the driver to hold each frame
// in its sleep instead of in Present.

use gui_2::graphics::{AdapterChoice, Gpu, PresentStep, Presenter};
use gui_2::{ReflexPacer, Window, capped_rate, clock};
use windows_bindings_raw::{MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint, POINT, PostMessageW};

const CAP: f64 = 60.0;

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-9, "{actual} isn't {expected}");
}

// NVIDIA's cap for G-SYNC with vertical sync, floor(R - R² / 3600).
#[test]
fn the_cap_is_nvidia_s_for_g_sync() {
    close(capped_rate(240.0), 224.0);
    close(capped_rate(60.0), 59.0);
    close(capped_rate(120.0), 116.0);
    close(capped_rate(144.0), 138.0);
    // 157.44 and 188.89, rounded down, as NVIDIA's Max Frame Rate takes whole
    // numbers.
    close(capped_rate(165.0), 157.0);
    close(capped_rate(200.0), 188.0);
    // 115.998. Windows' refresh rate for a 120 Hz mode can be 119.998 Hz.
    close(capped_rate(119.998), 115.0);
    close(capped_rate(59.94), 58.0);
    for refresh in [60.0, 120.0, 144.0, 165.0, 240.0, 360.0] {
        assert!(1.0 / capped_rate(refresh) > 1.0 / refresh, "{refresh} Hz");
    }
}

// In ticks. `waited` is the wait for the GPU and DXGI since the last frame's
// Present.
struct Times {
    start: i64,
    slept: i64,
    present: i64,
    waited: i64,
}

// PC Latency Stats' ping comes before the frames that `pings` has.
fn run_frames(count: usize, pings: &[usize]) -> (Vec<Times>, Vec<PresentStep>) {
    let monitor = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY as u32) };
    let mut window = Window::create("ReflexPacerTest", monitor, false).unwrap();
    let mut gpu = Gpu::with_streamline(AdapterChoice::HighPerformance).unwrap();
    assert!(gpu.name.contains("NVIDIA"), "KGames needs an NVIDIA GPU, and the fastest here is {}", gpu.name);
    let (width, height) = window.client_size();
    let mut presenter = Presenter::new(&gpu, window.hwnd(), width, height).unwrap();
    let mut reflex = ReflexPacer::new(gpu.reflex().unwrap(), capped_rate(240.0), true).unwrap();
    assert_eq!(reflex.rate(), 224.0);
    reflex.set_rate(CAP);
    assert_eq!(reflex.rate(), CAP);
    assert!(reflex.boost());
    reflex.set_boost(false);
    assert!(!reflex.boost());
    reflex.set_boost(true);
    assert!(reflex.boost() && reflex.rate() == CAP);
    reflex.check().unwrap();
    assert_eq!(reflex.check(), Ok(()));
    assert_ne!(reflex.ping_message(), 0);
    window.set_ping_message(reflex.ping_message());

    let mut times = Vec::new();
    let mut steps = Vec::new();
    let mut presented_at = clock::now();
    while times.len() < count {
        window.pump();
        if pings.contains(&times.len()) {
            assert!(unsafe { PostMessageW(window.hwnd(), reflex.ping_message(), 0, 0) }.as_bool());
        }
        if !presenter.poll_ready(&gpu) {
            presenter.wait_ready(&gpu, 100).unwrap();
            continue;
        }
        let waited = clock::now() - presented_at;
        let before = clock::now();
        reflex.start();
        if window.take_ping() {
            reflex.pinged();
        }
        let start = clock::now();
        reflex.simulated();
        let frame = presenter.begin().unwrap();
        unsafe { frame.clear([1.0; 4]) };
        steps.clear();
        let mut presented = 0;
        presenter
            .present_marked(&mut gpu, frame, |step| {
                match step {
                    PresentStep::Presenting => presented = clock::now(),
                    PresentStep::Presented => presented = clock::now() - presented,
                    PresentStep::Submitted => {}
                }
                steps.push(step);
                reflex.presenting(step);
            })
            .unwrap();
        presented_at = clock::now();
        times.push(Times {
            start,
            slept: start - before,
            present: presented,
            waited,
        });
        assert_eq!(reflex.check(), Ok(()));
    }
    assert_eq!(reflex.frames(), count as u32);
    assert!(!window.take_ping());
    (times, steps)
}

#[test]
fn reflex_s_pacer_paces_a_swap_chain_s_frames_and_marks_them() {
    let (times, steps) = run_frames(10, &[3, 7]);
    assert_eq!(times.len(), 10);
    assert_eq!(steps, [PresentStep::Submitted, PresentStep::Presenting, PresentStep::Presented]);
}

// It times real presents to within a millisecond, so run it on an idle machine,
// with `cargo test -p gui-2-tests --test reflex -- --ignored`. The sleep and
// the wait for DXGI share each frame's wait differently from run to run,
// depending on where the frames land among the display's refreshes.
#[test]
#[ignore = "times real presents: run it on an idle machine"]
fn the_driver_holds_frames_in_its_sleep_at_the_cap_not_in_present() {
    let (times, _) = run_frames(120, &[]);
    let median = |mut values: Vec<f64>| {
        values.sort_by(f64::total_cmp);
        values[values.len() / 2]
    };
    let times = &times[30..];
    let interval = median(times.windows(2).map(|pair| clock::milliseconds(pair[1].start - pair[0].start)).collect());
    let slept = median(times.iter().map(|frame| clock::milliseconds(frame.slept)).collect());
    let present = median(times.iter().map(|frame| clock::milliseconds(frame.present)).collect());
    let waited = median(times.iter().map(|frame| clock::milliseconds(frame.waited)).collect());
    let cap = 1000.0 / CAP;
    assert!((interval - cap).abs() < 0.1, "frames started {interval:.3} ms apart, not {cap:.3} ms");
    assert!(slept > 3.0, "the driver held frames {slept:.3} ms in its sleep");
    assert!(slept + waited > cap - 2.0, "frames waited {slept:.3} ms in the sleep and {waited:.3} ms for DXGI");
    assert!(present < 1.0, "Present took {present:.3} ms");
}
