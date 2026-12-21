// NVIDIA Reflex's frame pacer, ReflexPacer, through NVIDIA Streamline, which
// paces every frame of every run, and its cap, NVIDIA's for G-SYNC. And
// Reflex on a real D3D12 swap chain, which is Streamline's proxy, in a window
// that's never shown, so never takes focus, on the NVIDIA GPU that KGames
// needs, the main loop's way: each frame waits for the GPU and DXGI, then
// starts with Reflex's sleep, marks the end of its simulation, and marks its
// present's steps as it presents. And PC Latency Stats' ping, which comes
// after the window's messages, and which the window hands on to the frame
// after its sleep, as it reads its input. A hidden window's frames are
// composed at the display's fixed rate, without G-SYNC, so the cap here is
// 60, which is below any display's rate, and the driver holds each frame in
// its sleep, at the cap, instead of in Present.

use gui_2::graphics::{AdapterChoice, Gpu, PresentStep, Presenter};
use gui_2::{ReflexPacer, Window, capped_rate, clock};
use windows_bindings_raw::{MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint, POINT, PostMessageW};

const CAP: f64 = 60.0;

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-9, "{actual} isn't {expected}");
}

// The cap is NVIDIA's for G-SYNC with vertical sync, floor(R - R² / 3600),
// which NVIDIA's Max Frame Rate is set to as well: 224 on 015JSG, at 240 Hz.
#[test]
fn the_cap_is_nvidia_s_for_g_sync() {
    close(capped_rate(240.0), 224.0);
    close(capped_rate(60.0), 59.0);
    close(capped_rate(120.0), 116.0);
    close(capped_rate(144.0), 138.0);
    // Rounded down, as NVIDIA's Max Frame Rate takes whole numbers: 157.44
    // at 165 Hz, and 188.89 at 200 Hz, which rounding to the nearest would
    // make 189.
    close(capped_rate(165.0), 157.0);
    close(capped_rate(200.0), 188.0);
    // From the refresh rate as Windows says it is, not rounded, like the
    // 119.998 Hz of a 120 Hz mode, for which the formula gives 115.998.
    close(capped_rate(119.998), 115.0);
    close(capped_rate(59.94), 58.0);
    // A frame's interval is always longer than the display's refresh.
    for refresh in [60.0, 120.0, 144.0, 165.0, 240.0, 360.0] {
        assert!(1.0 / capped_rate(refresh) > 1.0 / refresh, "{refresh} Hz");
    }
}

// A frame's times: when it started, after Reflex's sleep, how long the sleep
// held it, how long its Present took, and how long the loop waited for the
// GPU and DXGI before it, after the last frame's Present, in ticks.
struct Times {
    start: i64,
    slept: i64,
    present: i64,
    waited: i64,
}

// Runs `count` frames with Reflex's pacer at CAP, and returns their times,
// and the steps of the last frame's present. PC Latency Stats' ping comes
// before the frames that `pings` has.
fn run_frames(count: usize, pings: &[usize]) -> (Vec<Times>, Vec<PresentStep>) {
    let monitor = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY as u32) };
    let mut window = Window::create("ReflexPacerTest", monitor, false).unwrap();
    let mut gpu = Gpu::with_streamline(AdapterChoice::HighPerformance).unwrap();
    assert!(gpu.name.contains("NVIDIA"), "KGames needs an NVIDIA GPU, and the fastest here is {}", gpu.name);
    let (width, height) = window.client_size();
    let mut presenter = Presenter::new(&gpu, window.hwnd(), width, height).unwrap();
    // Reflex's low latency mode is on from the start, at the cap, and stays
    // at a cap: another, then this one again.
    let mut reflex = ReflexPacer::new(gpu.reflex().unwrap(), capped_rate(240.0), true).unwrap();
    assert_eq!(reflex.rate(), 224.0);
    reflex.set_rate(CAP);
    assert_eq!(reflex.rate(), CAP);
    // Boost goes off and on again, at the cap that it was set to.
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
        // As the main loop does.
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

// The driver takes the sleep and every marker, frame after frame, the ping's
// too, and a change of the cap, and each frame marks its present's steps in
// order.
#[test]
fn reflex_s_pacer_paces_a_swap_chain_s_frames_and_marks_them() {
    let (times, steps) = run_frames(10, &[3, 7]);
    assert_eq!(times.len(), 10);
    assert_eq!(steps, [PresentStep::Submitted, PresentStep::Presenting, PresentStep::Presented]);
}

// This times real presents to within a millisecond, so it runs only when
// asked, on an otherwise idle machine, with
// `cargo test -p gui-2-tests --test reflex -- --ignored`. A frame waits for
// its turn before it reads its input: in the driver's sleep, and in the
// loop's wait for DXGI, which takes the frame as the display's next refresh
// composes the hidden window, wherever the frames land among the refreshes,
// which changes from run to run. On 2026-12-15, through NVAPI, the driver
// held each frame about 16.2 ms in its sleep, and Present took about 0.2 ms.
// On 2026-12-16, both through NVAPI and through Streamline, the sleep held
// each frame 8.8 to 14.5 ms, the wait for DXGI 1.9 to 7.6 ms, and Present
// took 0.1 to 0.2 ms.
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
