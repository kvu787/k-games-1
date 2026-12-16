// Which frame pacer starts the frames, which Ctrl+Shift+Alt+F9 switches
// between: none, KGames' own, here, or NVIDIA Reflex's (see
// application/reflex.rs).
//
// KGames' frame pacer, for a variable refresh rate, like G-SYNC's (see
// Documentation/FramePacer.md). Each frame starts a fixed time after DXGI's
// frame latency waitable object said that the last one got to the screen, as
// the driver let it go to the display: the interval of NVIDIA's cap for
// G-SYNC with vertical sync, floor(refresh - refresh² / 3600), 115 frames a
// second at the 119.998 Hz that Windows says the 120 Hz displays here run at,
// less WORST_FRAME_TIME_MS, the longest that a frame takes from its start to
// the screen, and GRACE_MS more, 7.70 ms at 119.998 Hz. NVIDIA's
// limiter at the cap, which the user sets, lets frames go on a fixed
// schedule, its interval apart: each no sooner than its interval after the
// time that the last one was due to go, not after the limiter let it go,
// which is sometimes later. So each frame gets there a little before the
// limiter can let it go, and the limiter lets it go at its interval: frames
// come at the cap, and the input that each read is only a little older than
// it could be. In a run that isn't interrupted, when the waitable signals is
// the only thing that changes from frame to frame.
//
// A frame that starts more than LATE_TOLERANCE_MS after its time is late,
// whatever held it up: the GPU or DXGI not being ready, or the thread waking
// or running late. One whose time on the screen isn't known, like while
// Windows composes the window's frames, has the next start the cap's interval
// after it.
//
// On each pass, once it has handled the window's messages, the main loop
// asks `Pacer::pace` what to do: wait for DXGI to say that the last frame is
// on the screen, sleep, spin, or start the frame. `WaitTimer` sleeps most of
// the wait on a Windows 11 high-resolution waitable timer, waking at once for
// window messages, and `spin_until` spins only the last `SPIN_TAIL_MS`, on
// the clock alone, without handling messages, then the frame starts.
use graphics::Shown;
use present_timing::PresentMode;
use windows_api_raw::*;
use windows_core::{Error, PCWSTR, Result};

use crate::platform::clock;

// Which frame pacer starts each frame. Every run starts with KGames', and
// Ctrl+Shift+Alt+F9 switches to the next, in this order, and from Reflex
// back to none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FramePacer {
    // None: each frame starts as soon as DXGI can take another, and NVIDIA's
    // limiter holds it in Present until its cap lets it go.
    Off,
    // KGames' own, `Pacer`: each frame starts a fixed time after the last
    // got to the screen.
    #[default]
    KGames,
    // NVIDIA Reflex's low latency mode, through NVIDIA Streamline, at the
    // same cap: the driver holds each frame in slReflexSleep, before it reads
    // its input, until it can start without waiting after it (see
    // application/reflex.rs).
    Reflex,
}

impl FramePacer {
    pub const ALL: [FramePacer; 3] = [FramePacer::Off, FramePacer::KGames, FramePacer::Reflex];

    // The one that Ctrl+Shift+Alt+F9 switches to from this one.
    pub fn next(self) -> FramePacer {
        match self {
            FramePacer::Off => FramePacer::KGames,
            FramePacer::KGames => FramePacer::Reflex,
            FramePacer::Reflex => FramePacer::Off,
        }
    }

    // Its name, as the scripts' state has it.
    pub fn name(self) -> &'static str {
        match self {
            FramePacer::Off => "Off",
            FramePacer::KGames => "KGames",
            FramePacer::Reflex => "Reflex",
        }
    }
}

// What paces the frames, as the PerfBar says it: the frame pacer that's
// switched on, with the cap that it keeps them to, in a run that can pace
// them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pacing {
    // Nothing: the pacers are switched off, or the run can't pace, like a
    // scripted one.
    Off,
    // KGames' pacer, at the cap.
    KGames(f64),
    // NVIDIA Reflex's, at the cap.
    Reflex(f64),
    // Nothing: switched to Reflex's, but NVIDIA's driver didn't start it, or
    // stopped it.
    NoReflex,
}

// How long after its time a frame can start, and not be late, in
// milliseconds: the few microseconds from the spin's end to the frame's
// start, as the loop checks that the GPU and DXGI are ready, are well within
// it.
pub const LATE_TOLERANCE_MS: f64 = 0.25;

// How many milliseconds before a frame's time the loop wakes from the
// waitable timer and spins the rest, so that the frame starts within a few
// microseconds of its time without keeping a core busy all frame. The timer
// woke up to 1.3 ms after its target on 2026-12-12. The spin watches the
// clock alone, and messages that come during it wait for the frame: when the
// loop handled messages as it spun, with other threads keeping every core
// busy, PeekMessage on the empty queue, called hundreds of times a frame,
// took up to 2 ms, and a quarter of the frames were late.
pub const SPIN_TAIL_MS: f64 = 1.5;

// Spins on the performance counter until `at`, without handling messages or
// giving up the CPU: the last SPIN_TAIL_MS of a frame's wait.
pub fn spin_until(at: i64) {
    while clock::now() < at {
        std::hint::spin_loop();
    }
}

// The frame rate cap for G-SYNC with vertical sync, for a display at
// `refresh_rate` Hz, that the user sets NVIDIA's Max Frame Rate to:
// floor(R - R² / 3600), where R is the refresh rate as Windows says it is, not
// rounded. Windows says that the 120 Hz mode of the displays here runs at
// 119.998 Hz, for which the formula gives 115.998, rounded down to 115, as
// it does for the rate of the mode's signal timing, 497.75 MHz over
// 2720 × 1525 pixels, 119.9976 Hz.
// At exactly 120 Hz, it would be 116, 138 at 144 Hz, and 224 at 240 Hz. The
// formula is one that NVIDIA's Reflex and Ultra Low Latency modes are said to
// use, which NVIDIA doesn't publish, and the cap is rounded down because Max
// Frame Rate takes whole numbers, and down keeps at least the margin below
// the display's rate that the formula leaves. It keeps frames below the
// display's rate, so that most come more than its refresh interval apart, by
// 0.36 ms at 119.998 Hz. Not all do: the limiter's late releases bring a few
// closer, and such a frame waits for the display to finish scanning out the
// last one.
pub fn capped_rate(refresh_rate: f64) -> f64 {
    (refresh_rate - refresh_rate * refresh_rate / 3600.0).floor()
}

// The longest that the pacer counts on a frame taking from its start to the
// screen, in milliseconds: a constant, not measured as the program runs.
// Without waiting in NVIDIA's limiter, SpinningCarTest2's frames took 0.64 ms
// (the median) and 1.14 ms (the 99th percentile) to get to the screen when it
// was chosen, and 0.58 ms and 0.93 ms on 2026-12-12, on another display, and
// with 0.9 ms, frames came 116.0 a second with the cap at 116.
pub const WORST_FRAME_TIME_MS: f64 = 0.9;

// How much sooner than NVIDIA's limiter can let it go the pacer has each
// frame get there, on top of WORST_FRAME_TIME_MS, in milliseconds.
pub const GRACE_MS: f64 = 0.1;

// Whether the display takes the window's frames directly, like with G-SYNC
// for full screen, so that DXGI says when each got there as the driver let
// it go: as the newest frame on the screen got there, which the PerfBar's
// ETW session says, or if it can't, as while the window has focus and fills
// its display, `full_screen`. Not while Windows composes them, at the
// display's fixed refreshes, as a frame then gets to the screen at the next
// refresh, whenever the driver let it go.
pub fn takes_frames_directly(mode: Option<PresentMode>, full_screen: bool) -> bool {
    match mode {
        Some(PresentMode::IndependentFlip | PresentMode::OverlayPlane | PresentMode::LegacyFlip) => true,
        Some(PresentMode::Unknown) | None => full_screen,
        Some(PresentMode::LegacyCopy | PresentMode::ComposedFlip | PresentMode::ComposedGpuCopy | PresentMode::ComposedCpuCopy) => false,
    }
}

// What the main loop does next on a pass, once it has handled the window's
// messages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    // Wait for DXGI's frame latency waitable object to say that the last
    // frame is on the screen, waking for messages, tell the pacer what the
    // wait found with `Pacer::heard`, and pass again.
    WaitForScreen,
    // Sleep on the wait timer until this time on the performance counter,
    // SPIN_TAIL_MS before the frame's, waking for messages, and pass again.
    Sleep(i64),
    // Spin until this time, the frame's, with `spin_until`, then start the
    // frame.
    Spin(i64),
    // Start the frame, once the GPU and DXGI are ready.
    Start,
}

// When each frame starts, from when the last got to the screen.
#[derive(Clone, Debug)]
pub struct Pacer {
    rate: f64,
    interval: i64,
    late_tolerance: i64,
    spin_tail: i64,
    // The interval less WORST_FRAME_TIME_MS and GRACE_MS: how long after DXGI
    // says that a frame got to the screen the next is due.
    after_screen: i64,
    // When the next frame is due, on the performance counter, or None if it
    // starts at once.
    next: Option<i64>,
    // Whether a frame is on its way to the screen, until DXGI says that it's
    // there.
    showing: bool,
}

impl Pacer {
    // A pacer that starts frames 1 / `rate` seconds after the last got to the
    // screen, less WORST_FRAME_TIME_MS and GRACE_MS, on the performance
    // counter. None if the rate isn't above 0.
    pub fn new(rate: f64) -> Option<Pacer> {
        Pacer::with_frequency(rate, clock::frequency())
    }

    // As `new`, on a counter of `frequency` ticks a second, for tests.
    pub fn with_frequency(rate: f64, frequency: i64) -> Option<Pacer> {
        if !rate.is_finite() || rate <= 0.0 || frequency <= 0 {
            return None;
        }
        let ticks = |seconds: f64| (seconds * frequency as f64).round() as i64;
        let interval = ticks(1.0 / rate);
        Some(Pacer {
            rate,
            interval,
            late_tolerance: ticks(LATE_TOLERANCE_MS / 1000.0),
            spin_tail: ticks(SPIN_TAIL_MS / 1000.0),
            after_screen: interval - ticks((WORST_FRAME_TIME_MS + GRACE_MS) / 1000.0),
            next: None,
            showing: false,
        })
    }

    // The frames a second that it keeps to, at most.
    pub fn rate(&self) -> f64 {
        self.rate
    }

    // The time from one frame getting to the screen to the next, in ticks.
    pub fn interval_ticks(&self) -> i64 {
        self.interval
    }

    pub fn spin_tail_ticks(&self) -> i64 {
        self.spin_tail
    }

    // How long after DXGI says that a frame got to the screen the next is
    // due, in ticks.
    pub fn after_screen_ticks(&self) -> i64 {
        self.after_screen
    }

    // When the next frame is due, or None if it can start at once.
    pub fn due(&self) -> Option<i64> {
        self.next
    }

    // What the main loop does next, at `now`. While a frame is on its way to
    // the screen, the loop waits for DXGI to say that it's there, if the
    // display takes the window's frames directly, as
    // `takes_frames_directly`, which is only asked then, says. If it doesn't,
    // the frame's time on the screen won't be known, and the pacer forgets
    // it: the next is due an interval after its time. Then the loop sleeps
    // until SPIN_TAIL_MS before the next frame's time, spins the rest, and
    // starts it.
    pub fn pace(&mut self, now: i64, takes_frames_directly: impl FnOnce() -> bool) -> Pace {
        if self.showing {
            if takes_frames_directly() {
                return Pace::WaitForScreen;
            }
            self.forget_showing();
        }
        match self.next {
            Some(due) if due - now > self.spin_tail => Pace::Sleep(due - self.spin_tail),
            Some(due) if due > now => Pace::Spin(due),
            _ => Pace::Start,
        }
    }

    // What a wait for the last frame to get to the screen found, at `now`, as
    // the wait ended: DXGI said that it got there just now, or had said so
    // before, at a time that isn't known, which forgets it, or not yet.
    pub fn heard(&mut self, shown: Shown, now: i64) {
        match shown {
            Shown::Now => self.shown(now),
            Shown::Before => self.forget_showing(),
            Shown::NotYet => {}
        }
    }

    // A frame started at `now`, which is due or past it. Returns whether it
    // was late. Until it's on the screen, the next frame is due an interval
    // after this one's time, which is when it was due, not the few
    // microseconds later that it started, or `now` if it was late or the
    // first.
    pub fn start(&mut self, now: i64) -> bool {
        let late = self.next.is_some_and(|due| now - due > self.late_tolerance);
        let time = match self.next {
            Some(due) if !late => due,
            _ => now,
        };
        self.next = Some(time + self.interval);
        self.showing = true;
        late
    }

    // Whether the last frame that started is on its way to the screen, and
    // the loop should wait for DXGI to say that it's there.
    pub fn showing(&self) -> bool {
        self.showing
    }

    // DXGI said at `at` that the last frame that started was on the screen:
    // its frame latency waitable object signaled, as the driver let the
    // frame go to the display. The next frame is due the interval less
    // WORST_FRAME_TIME_MS and GRACE_MS after that, whatever this one took.
    pub fn shown(&mut self, at: i64) {
        if !self.showing {
            return;
        }
        self.showing = false;
        self.next = Some(at + self.after_screen);
    }

    // The last frame that started got to the screen at a time that isn't
    // known, as something else took DXGI's signal: the next frame stays due
    // an interval after its time.
    pub fn forget_showing(&mut self) {
        self.showing = false;
    }

    // Starts again, with the next frame at once, which isn't late: after the
    // window was minimized or resized. A frame on its way to the screen is
    // forgotten, as the loop may not wait for it.
    pub fn restart(&mut self) {
        self.next = None;
        self.showing = false;
    }
}

// A Windows 11 high-resolution waitable timer that sleeps until a time on
// the performance counter, or until a window message comes, whichever is
// first.
pub struct WaitTimer {
    handle: HANDLE,
}

impl WaitTimer {
    pub fn new() -> Result<Self> {
        let flags = (CREATE_WAITABLE_TIMER_MANUAL_RESET | CREATE_WAITABLE_TIMER_HIGH_RESOLUTION) as u32;
        let handle = unsafe { CreateWaitableTimerExW(None, PCWSTR::null(), flags, TIMER_ALL_ACCESS as u32) };
        if handle.0.is_null() {
            return Err(Error::from_thread());
        }
        Ok(Self { handle })
    }

    // Sleeps until `wake_at` on the performance counter, or until a window
    // message comes to the calling thread's queue.
    pub fn wait_until_or_message(&self, wake_at: i64) {
        let remaining = wake_at - clock::now();
        if remaining <= 0 {
            return;
        }
        // A negative due time is relative, in 100-nanosecond intervals.
        let ticks_100ns = (remaining as i128 * 10_000_000 / clock::frequency() as i128).max(1) as i64;
        let due = -ticks_100ns;
        let armed = unsafe { SetWaitableTimerEx(self.handle, &due, 0, None, None, None, 0) }.as_bool();
        if armed {
            let handles = [self.handle];
            unsafe {
                let _ = MsgWaitForMultipleObjects(Some(&handles), false, INFINITE, QS_ALLINPUT as u32);
            }
        }
    }
}

impl Drop for WaitTimer {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.handle);
        }
    }
}
