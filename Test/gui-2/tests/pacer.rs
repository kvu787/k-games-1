// The frame pacer, without a window: NVIDIA's cap, each frame due the same
// time after the last got to the screen, the cap's interval less the worst
// frame time and the grace, whatever the last took, frames whose times on
// the screen aren't known, late frames, and starting again. Then what the
// main loop does on each pass, when it hears when frames got to the screen,
// its wait timer, which wakes for window messages, and, when asked, a real
// swap chain's frames.

use std::cell::Cell;

use gui_2::clock;
use gui_2::graphics::{AdapterChoice, Gpu, Presenter, Shown};
use gui_2::{GRACE_MS, LATE_TOLERANCE_MS, Pace, Pacer, SPIN_TAIL_MS, WORST_FRAME_TIME_MS, WaitTimer, Window, capped_rate, spin_until, takes_frames_directly};
use present_timing::PresentMode;
use windows_bindings_raw::*;

// 10 MHz, Windows 11's performance counter: 10,000 ticks a millisecond.
const FREQUENCY: i64 = 10_000_000;

fn ticks(ms: f64) -> i64 {
    (ms * FREQUENCY as f64 / 1000.0).round() as i64
}

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-9, "{actual} isn't {expected}");
}

#[test]
fn the_rate_is_nvidia_s_cap_for_g_sync() {
    close(capped_rate(120.0), 116.0);
    close(capped_rate(144.0), 138.0);
    close(capped_rate(240.0), 224.0);
    close(capped_rate(60.0), 59.0);
    // Rounded down, as NVIDIA's Max Frame Rate takes whole numbers: 157.44
    // at 165 Hz, and 188.89 at 200 Hz, which rounding to the nearest would
    // make 189.
    close(capped_rate(165.0), 157.0);
    close(capped_rate(200.0), 188.0);
    // From the refresh rate as Windows says it is, not rounded: Windows says
    // that the 120 Hz mode of the displays here runs at 119.998 Hz, for which
    // the formula gives 115.998, rounded down to 115, as it does for the rate
    // of the mode's signal timing, 497.75 MHz over 2720 × 1525 pixels.
    close(capped_rate(119.998), 115.0);
    close(capped_rate(497_750_000.0 / (2720.0 * 1525.0)), 115.0);
    close(capped_rate(143.998), 138.0);
    close(capped_rate(119.88), 115.0);
    close(capped_rate(59.94), 58.0);
    // A frame's interval is always longer than the display's refresh.
    for refresh in [60.0, 120.0, 144.0, 165.0, 240.0, 360.0] {
        assert!(1.0 / capped_rate(refresh) > 1.0 / refresh, "{refresh} Hz");
    }
    let pacer = Pacer::with_frequency(116.0, FREQUENCY).unwrap();
    assert_eq!(pacer.rate(), 116.0);
    assert_eq!(pacer.interval_ticks(), ticks(1000.0 / 116.0));
    assert_eq!(pacer.spin_tail_ticks(), ticks(SPIN_TAIL_MS));
    assert_eq!(WORST_FRAME_TIME_MS, 0.9);
    assert_eq!(GRACE_MS, 0.1);
    // 8.62 ms less 0.9 ms and 0.1 ms: 7.62 ms.
    assert_eq!(pacer.after_screen_ticks(), pacer.interval_ticks() - ticks(1.0));
    assert_eq!(pacer.after_screen_ticks(), 76_207);
}

#[test]
fn rates_that_aren_t_above_0_have_no_pacer() {
    for rate in [0.0, -60.0, f64::NAN, f64::INFINITY] {
        assert!(Pacer::with_frequency(rate, FREQUENCY).is_none(), "{rate}");
    }
    assert!(Pacer::with_frequency(116.0, 0).is_none());
}

#[test]
fn the_first_frame_starts_at_once_and_the_next_an_interval_after_it_until_it_s_on_the_screen() {
    let mut pacer = Pacer::with_frequency(116.0, FREQUENCY).unwrap();
    let interval = pacer.interval_ticks();
    assert_eq!(pacer.due(), None);
    assert!(!pacer.start(ticks(100.0)));
    assert!(pacer.showing());
    assert_eq!(pacer.due(), Some(ticks(100.0) + interval));
}

// Starts the frame that's due, a few microseconds after its time, as the
// loop's spin sees it, which reaches the screen `took_ms` after its start.
// Returns when it started, when it got to the screen, and whether it was
// late.
fn frame(pacer: &mut Pacer, took_ms: f64) -> (i64, i64, bool) {
    let started = pacer.due().unwrap_or(0) + ticks(0.02);
    let late = pacer.start(started);
    assert!(pacer.showing());
    let screen = started + ticks(took_ms);
    pacer.shown(screen);
    assert!(!pacer.showing());
    (started, screen, late)
}

// Each frame is due the same time after the last got to the screen, however
// long that one took: when DXGI says that a frame got there is the only
// thing that moves the next.
#[test]
fn each_frame_is_due_the_same_time_after_the_last_got_to_the_screen_whatever_it_took() {
    let mut pacer = Pacer::with_frequency(116.0, FREQUENCY).unwrap();
    let after = pacer.after_screen_ticks();
    pacer.start(0);
    pacer.shown(ticks(0.32));
    assert_eq!(pacer.due(), Some(ticks(0.32) + after));
    for frame_number in 0..1000 {
        let took = [0.3, 0.2, 0.45, 0.9, 0.3, 2.0, 0.1, 0.3][frame_number % 8];
        let (_, screen, late) = frame(&mut pacer, took);
        assert!(!late);
        assert_eq!(pacer.due(), Some(screen + after));
    }
}

// Frames that take as long to get to the screen start the same time apart:
// that time after the last got there, and as long as they take.
#[test]
fn frames_that_take_as_long_start_the_same_time_apart() {
    let mut pacer = Pacer::with_frequency(116.0, FREQUENCY).unwrap();
    let after = pacer.after_screen_ticks();
    pacer.start(0);
    pacer.shown(ticks(0.32));
    for _ in 0..1000 {
        let due = pacer.due().unwrap();
        frame(&mut pacer, 0.3);
        assert_eq!(pacer.due(), Some(due + ticks(0.02) + ticks(0.3) + after));
    }
}

// A slow frame gets to the screen late, and the next starts later by as
// much, so NVIDIA's limiter doesn't hold it for the rest. The ones after it
// are as far apart as before.
#[test]
fn a_frame_that_gets_to_the_screen_late_moves_the_next_one_later() {
    let mut pacer = Pacer::with_frequency(116.0, FREQUENCY).unwrap();
    let after = pacer.after_screen_ticks();
    pacer.start(0);
    pacer.shown(ticks(0.32));
    for _ in 0..10 {
        frame(&mut pacer, 0.3);
    }
    let due = pacer.due().unwrap();
    let (_, screen, _) = frame(&mut pacer, 5.3);
    assert_eq!(pacer.due(), Some(screen + after));
    assert_eq!(pacer.due(), Some(due + ticks(0.02) + ticks(5.3) + after));
    for _ in 0..10 {
        let due = pacer.due().unwrap();
        let (_, _, late) = frame(&mut pacer, 0.3);
        assert!(!late);
        assert_eq!(pacer.due(), Some(due + ticks(0.32) + after));
    }
}

// A program whose frames take longer from now on: the next frame starts
// later by as much at once, as there's nothing that the pacer learns.
#[test]
fn frames_that_take_longer_from_now_on_move_the_next_later_at_once() {
    let mut pacer = Pacer::with_frequency(116.0, FREQUENCY).unwrap();
    let after = pacer.after_screen_ticks();
    pacer.start(0);
    pacer.shown(ticks(0.32));
    for _ in 0..10 {
        frame(&mut pacer, 0.3);
    }
    for _ in 0..20 {
        let due = pacer.due().unwrap();
        frame(&mut pacer, 3.3);
        assert_eq!(pacer.due(), Some(due + ticks(0.02) + ticks(3.3) + after));
    }
}

// A frame that gets to the screen quicker than the worst frame time has the
// next due sooner than the cap's interval after its time, so that the next
// gets to NVIDIA's limiter before it can let it go, which then holds it.
#[test]
fn after_a_quick_frame_the_next_is_due_sooner_than_an_interval_after_it() {
    let mut pacer = Pacer::with_frequency(116.0, FREQUENCY).unwrap();
    let interval = pacer.interval_ticks();
    pacer.start(0);
    pacer.shown(ticks(0.32));
    let due = pacer.due().unwrap();
    frame(&mut pacer, 0.1);
    // It started 0.02 ms after it was due, and the next is due 0.1 + 7.62 ms
    // after that: 0.88 ms sooner than the cap's 8.62 ms after its time.
    assert_eq!(pacer.due(), Some(due + interval - ticks(0.88)));
}

// While Windows composes the window's frames, the loop doesn't hear when
// they got to the screen: each is due an interval after the last one's time,
// a few microseconds before it started, so that they don't drift.
#[test]
fn frames_whose_times_on_the_screen_aren_t_known_start_an_interval_apart_without_drifting() {
    let mut pacer = Pacer::with_frequency(116.0, FREQUENCY).unwrap();
    let interval = pacer.interval_ticks();
    pacer.start(0);
    for frame in 1..=1000 {
        let due = pacer.due().unwrap();
        assert_eq!(due, frame * interval);
        assert!(!pacer.start(due + ticks(0.02)));
        pacer.forget_showing();
        assert!(!pacer.showing());
    }
    assert_eq!(pacer.due(), Some(1001 * interval));
}

#[test]
fn a_frame_that_starts_after_its_time_and_the_tolerance_is_late_and_the_next_is_timed_from_it() {
    let mut pacer = Pacer::with_frequency(116.0, FREQUENCY).unwrap();
    let interval = pacer.interval_ticks();
    let after = pacer.after_screen_ticks();
    pacer.start(0);
    pacer.shown(ticks(0.3));
    // Within the tolerance: on time, and its time is when it was due, which
    // the next is due an interval after until it's on the screen.
    let due = pacer.due().unwrap();
    assert!(!pacer.start(due + ticks(LATE_TOLERANCE_MS)));
    assert_eq!(pacer.due(), Some(due + interval));
    pacer.shown(due + ticks(0.3));
    assert_eq!(pacer.due(), Some(due + ticks(0.3) + after));
    // A 5 ms hitch, while the GPU or DXGI wasn't ready: late, and its time
    // is when it started.
    let due = pacer.due().unwrap();
    let late = due + ticks(5.0);
    assert!(pacer.start(late));
    assert_eq!(pacer.due(), Some(late + interval));
    pacer.shown(late + ticks(0.3));
    assert_eq!(pacer.due(), Some(late + ticks(0.3) + after));
    // And then on time again.
    let due = pacer.due().unwrap();
    assert!(!pacer.start(due));
}

// After being minimized or resized, the next frame starts at once, and a
// frame on its way to the screen is forgotten.
#[test]
fn starting_again_starts_the_next_frame_at_once_and_forgets_the_frame_on_its_way() {
    let mut pacer = Pacer::with_frequency(116.0, FREQUENCY).unwrap();
    let after = pacer.after_screen_ticks();
    pacer.start(0);
    pacer.shown(ticks(0.3));
    for _ in 0..10 {
        frame(&mut pacer, 0.3);
    }
    pacer.start(pacer.due().unwrap());
    assert!(pacer.showing());
    pacer.restart();
    assert!(!pacer.showing());
    assert_eq!(pacer.due(), None);
    // Heard of without a frame on its way: nothing changes.
    pacer.shown(ticks(5_000.0));
    assert_eq!(pacer.due(), None);
    // Minimized for 10 seconds, and composed for a while once restored.
    assert!(!pacer.start(ticks(10_000.0)));
    pacer.shown(ticks(10_002.0));
    assert_eq!(pacer.due(), Some(ticks(10_002.0) + after));
}

#[test]
fn the_loop_hears_when_frames_get_to_the_screen_while_the_display_takes_them_directly() {
    for full_screen in [false, true] {
        for mode in [PresentMode::IndependentFlip, PresentMode::OverlayPlane, PresentMode::LegacyFlip] {
            assert!(takes_frames_directly(Some(mode), full_screen), "{mode:?}");
        }
        for mode in [PresentMode::LegacyCopy, PresentMode::ComposedFlip, PresentMode::ComposedGpuCopy, PresentMode::ComposedCpuCopy] {
            assert!(!takes_frames_directly(Some(mode), full_screen), "{mode:?}");
        }
        // Without the PerfBar's ETW session, or before it knows: as while the
        // window has focus and fills its display.
        assert_eq!(takes_frames_directly(Some(PresentMode::Unknown), full_screen), full_screen);
        assert_eq!(takes_frames_directly(None, full_screen), full_screen);
    }
}

// The pacer, after a frame that started at 0 and got to the screen at
// 0.3 ms, with the next due 7.62 ms after that.
fn after_a_frame_on_the_screen() -> Pacer {
    let mut pacer = Pacer::with_frequency(116.0, FREQUENCY).unwrap();
    pacer.start(0);
    pacer.shown(ticks(0.3));
    pacer
}

// A whole frame's passes of the main loop, while the display takes the
// window's frames directly: it waits for the screen until DXGI says that the
// frame got there, sleeps until the spin's tail before the next frame's
// time, spins until it, and starts it.
#[test]
fn the_loop_waits_for_the_screen_then_sleeps_then_spins_then_starts_the_frame() {
    let mut pacer = after_a_frame_on_the_screen();
    let tail = pacer.spin_tail_ticks();
    let due = pacer.due().unwrap();
    pacer.start(due);
    let next = due + pacer.interval_ticks();
    // A message woke the wait before DXGI said so: the loop waits again.
    assert_eq!(pacer.pace(due + ticks(0.1), || true), Pace::WaitForScreen);
    pacer.heard(Shown::NotYet, due + ticks(0.1));
    assert!(pacer.showing());
    assert_eq!(pacer.due(), Some(next));
    assert_eq!(pacer.pace(due + ticks(0.2), || true), Pace::WaitForScreen);
    let screen = due + ticks(0.3);
    pacer.heard(Shown::Now, screen);
    assert!(!pacer.showing());
    let due = screen + pacer.after_screen_ticks();
    assert_eq!(pacer.due(), Some(due));
    // Then sleeps until the spin's tail, however often messages wake it.
    for now in [screen, screen + ticks(1.0), due - tail - 1] {
        assert_eq!(pacer.pace(now, || unreachable!()), Pace::Sleep(due - tail));
    }
    // Then spins until the frame's time.
    for now in [due - tail, due - ticks(0.5), due - 1] {
        assert_eq!(pacer.pace(now, || unreachable!()), Pace::Spin(due));
    }
    // And starts the frame at its time, or after it, if it's late.
    for now in [due, due + ticks(5.0)] {
        assert_eq!(pacer.pace(now, || unreachable!()), Pace::Start);
    }
    assert!(!pacer.start(due));
    assert!(pacer.showing());
}

// DXGI had said that the frame got to the screen before the loop waited, at a
// time that isn't known: the next frame is due an interval after its time.
#[test]
fn a_frame_that_dxgi_said_was_on_the_screen_before_the_wait_is_forgotten() {
    let mut pacer = after_a_frame_on_the_screen();
    let due = pacer.due().unwrap();
    pacer.start(due);
    assert_eq!(pacer.pace(due + ticks(0.1), || true), Pace::WaitForScreen);
    pacer.heard(Shown::Before, due + ticks(0.1));
    assert!(!pacer.showing());
    let next = due + pacer.interval_ticks();
    assert_eq!(pacer.due(), Some(next));
    assert_eq!(pacer.pace(due + ticks(0.2), || unreachable!()), Pace::Sleep(next - pacer.spin_tail_ticks()));
}

// While Windows composes the window's frames, the loop doesn't wait for the
// screen: the pacer forgets the frame on its way, and the loop sleeps until
// the next one's time, an interval after the last one's.
#[test]
fn while_windows_composes_the_frames_the_loop_doesn_t_wait_for_the_screen() {
    let mut pacer = after_a_frame_on_the_screen();
    let due = pacer.due().unwrap();
    pacer.start(due);
    let next = due + pacer.interval_ticks();
    assert_eq!(pacer.pace(due + ticks(0.1), || false), Pace::Sleep(next - pacer.spin_tail_ticks()));
    assert!(!pacer.showing());
    assert_eq!(pacer.due(), Some(next));
}

// Whether the display takes the window's frames directly is only asked while
// a frame is on its way to the screen, once a pass, as the PerfBar's ETW
// session says.
#[test]
fn the_loop_asks_whether_the_display_takes_frames_directly_only_while_a_frame_is_on_its_way() {
    let mut pacer = Pacer::with_frequency(116.0, FREQUENCY).unwrap();
    let asked = Cell::new(0);
    let directly = || {
        asked.set(asked.get() + 1);
        true
    };
    // The first frame starts at once.
    assert_eq!(pacer.pace(0, directly), Pace::Start);
    assert_eq!(asked.get(), 0);
    pacer.start(0);
    assert_eq!(pacer.pace(ticks(0.1), directly), Pace::WaitForScreen);
    assert_eq!(pacer.pace(ticks(0.2), directly), Pace::WaitForScreen);
    assert_eq!(asked.get(), 2);
    pacer.heard(Shown::Now, ticks(0.3));
    pacer.pace(ticks(0.4), directly);
    assert_eq!(asked.get(), 2);
    // After starting again, with the next frame at once.
    pacer.start(pacer.due().unwrap());
    pacer.restart();
    assert_eq!(pacer.pace(ticks(20.0), directly), Pace::Start);
    assert_eq!(asked.get(), 2);
}

// The spin ends at its target, never before it.
#[test]
fn the_spin_ends_at_its_target() {
    let start = clock::now();
    let target = start + clock::frequency() / 1000;
    spin_until(target);
    assert!(clock::now() >= target);
    // A target in the past ends it at once.
    spin_until(start);
}

// A window message wakes the wait timer: one posted to the window before the
// wait, which the loop's last pass didn't see, at once, and one posted during
// it, as it comes. The wait would be 10 s without them, and the timer never
// wakes before its target, so a busy machine can't make this fail.
#[test]
fn the_wait_timer_wakes_for_a_window_message() {
    unsafe {
        let monitor = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY as u32);
        let mut window = Window::create("PacerMessage", monitor, false).unwrap();
        let timer = WaitTimer::new().unwrap();
        let ten_seconds = 10 * clock::frequency();
        window.pump();

        assert!(PostMessageW(Some(window.hwnd()), WM_APP as u32, WPARAM(0), LPARAM(0)).as_bool());
        let start = clock::now();
        timer.wait_until_or_message(start + ten_seconds);
        let elapsed = clock::milliseconds(clock::now() - start);
        assert!(elapsed < 5_000.0, "a message posted before the wait woke it after {elapsed:.3} ms");
        window.pump();

        // An HWND isn't Send, so the other thread takes its value.
        let hwnd = window.hwnd().0 as usize;
        let start = clock::now();
        let poster = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(20));
            PostMessageW(Some(HWND(hwnd as *mut _)), WM_APP as u32, WPARAM(0), LPARAM(0)).as_bool()
        });
        timer.wait_until_or_message(start + ten_seconds);
        let elapsed = clock::milliseconds(clock::now() - start);
        assert!(poster.join().unwrap());
        assert!(elapsed < 5_000.0, "a message posted during the wait woke it after {elapsed:.3} ms");
        window.pump();
    }
}

// A busy machine can only make the wait longer, so this holds whatever else
// is running.
#[test]
fn the_high_resolution_wait_timer_never_wakes_before_its_target() {
    let timer = WaitTimer::new().unwrap();
    let start = clock::now();
    let target = start + (0.003 * clock::frequency() as f64) as i64;
    timer.wait_until_or_message(target);
    let elapsed = clock::milliseconds(clock::now() - start);
    assert!(elapsed >= 2.0, "waited {elapsed:.3} ms for a 3 ms timer");
}

// This and the next test time real waits on the wall clock to within half a
// millisecond, so they fail when other processes keep every core busy, like a
// game compiling its shaders while RunLightly runs the tests at idle priority:
// with all 24 of a laptop's logical cores busy, a 3 ms wait took 1.2 s, and
// they failed every time, though they passed with 16 busy. Run them on an
// otherwise idle machine with `cargo test -p gui-2-tests --test pacer -- --ignored`.
#[test]
#[ignore = "times real waits: run it on an idle machine"]
fn the_high_resolution_wait_timer_sleeps_until_its_target() {
    let timer = WaitTimer::new().unwrap();
    // A target in the past returns at once.
    let before = clock::now();
    timer.wait_until_or_message(before - 10);
    assert!(clock::milliseconds(clock::now() - before) < 5.0);

    // A short relative target wakes up close to the requested time.
    let start = clock::now();
    let target = start + (0.003 * clock::frequency() as f64) as i64;
    timer.wait_until_or_message(target);
    let elapsed = clock::milliseconds(clock::now() - start);
    assert!((2.0..100.0).contains(&elapsed), "waited {elapsed:.3} ms for a 3 ms timer");
}

// Runs the main loop's pacing, `Pacer::pace`, on a real D3D12 swap chain
// with vertical sync, in a window that's never shown, so never takes focus,
// at the primary display's cap: a hidden window's frames are composed at the
// display's fixed rate, without G-SYNC, so the loop doesn't hear when they
// got to the screen, and frames start an interval apart, to within a few
// microseconds, and never closer together. As 115 frames a second drift
// against 119.998 refreshes, about one frame in 23 waits for a refresh, and
// the next is late. With G-SYNC, none would be.
#[test]
#[ignore = "times real presents: run it on an idle machine"]
fn a_real_swap_chain_s_frames_start_on_the_pacer_s_schedule() {
    let all = displays::enumerate().unwrap();
    let display = displays::primary(&all).unwrap();
    let rate = capped_rate(display.refresh_rate.unwrap());

    let mut window = Window::create("PacerSwapChainTest", display.monitor, false).unwrap();
    let mut gpu = Gpu::new(AdapterChoice::Monitor(window.monitor())).unwrap();
    let (width, height) = window.client_size();
    let mut presenter = Presenter::new(&gpu, window.hwnd(), width, height).unwrap();
    let timer = WaitTimer::new().unwrap();
    let mut pacer = Pacer::new(rate).unwrap();

    let mut starts = Vec::new();
    let mut late = 0;
    while starts.len() < 300 {
        window.pump();
        match pacer.pace(clock::now(), || takes_frames_directly(None, window.focused())) {
            Pace::WaitForScreen => {
                let shown = presenter.wait_shown(100);
                pacer.heard(shown, clock::now());
                continue;
            }
            Pace::Sleep(until) => {
                timer.wait_until_or_message(until);
                continue;
            }
            Pace::Spin(until) => spin_until(until),
            Pace::Start => {}
        }
        if !presenter.poll_ready(&gpu) {
            presenter.wait_ready(&gpu, 100).unwrap();
            continue;
        }
        let now = clock::now();
        if pacer.start(now) {
            late += 1;
        }
        starts.push(now);
        let frame = presenter.begin().unwrap();
        unsafe { frame.clear([1.0; 4]) };
        presenter.present(&mut gpu, frame).unwrap();
    }

    let interval = 1000.0 / rate;
    let mut intervals: Vec<f64> = starts[10..].windows(2).map(|pair| clock::milliseconds(pair[1] - pair[0])).collect();
    intervals.sort_by(f64::total_cmp);
    let median = intervals[intervals.len() / 2];
    assert!((median - interval).abs() < 0.02, "frames started {median:.3} ms apart, not {interval:.3} ms");
    let early = intervals[intervals.len() / 100];
    assert!(early > interval - 0.3, "1% of frames started {early:.3} ms or less apart");
    assert!(late * 10 < starts.len(), "{late} of {} frames were late", starts.len());
}
