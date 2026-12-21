// NVIDIA Reflex's frame pacer, through NVIDIA Streamline (see
// Library/streamline), which paces every frame of every run: there's no
// other pacer, and no running without it. Reflex's low latency mode is on, at
// NVIDIA's cap for G-SYNC with vertical sync, `capped_rate`, which NVIDIA's
// Max Frame Rate is set to as well: 224 frames a second on 015JSG, at 240 Hz
// (see the README's prerequisites). Each frame starts once the GPU and DXGI
// are ready, and then the driver holds the thread in slReflexSleep until the
// frame can start late enough that it doesn't wait for NVIDIA's limiter after
// it reads its input: the limiter's wait moves from Present to before the
// input. Then the frame says where it is with PC Latency's markers, which go
// to the driver and to PC Latency Stats' ETW events: its simulation, the
// input and what it does, its Direct3D calls, and its Present. Every frame
// sleeps and marks, as NVIDIA asks.
//
// Reflex's boost keeps the GPU in its highest power state while the low
// latency mode holds frames back, at the cost of power, or doesn't. Without
// it, a GPU with little to draw stays in a lower one, where every few frames
// one takes longer than the cap (see README.md's Input latency). The
// ReflexBoost setting and --reflex-boost say which a run starts with, and
// Ctrl+Shift+Alt+F10 switches it, for the next frame on (see
// core/interface.rs).
//
// Streamline's functions fail only without NVIDIA's driver or GPU, and a run
// doesn't go on without Reflex, so `check` gives the first failure, which
// ends the run.

use graphics::PresentStep;
use streamline::{Frame, Marker, Options, Reflex};

// NVIDIA's cap for G-SYNC with vertical sync, in frames a second, for a
// display that Windows says runs at `refresh_rate` Hz, not rounded:
// floor(refresh - refresh² / 3600), 224 at 240 Hz, which the README's
// prerequisites set NVIDIA's Max Frame Rate to as well. The formula is one
// that NVIDIA's Reflex and Ultra Low Latency modes are said to use, which
// NVIDIA doesn't publish, and the cap is rounded down because Max Frame Rate
// takes whole numbers, and down keeps at least the margin below the display's
// rate that the formula leaves, so that frames come more than the display's
// refresh interval apart.
pub fn capped_rate(refresh_rate: f64) -> f64 {
    (refresh_rate - refresh_rate * refresh_rate / 3600.0).floor()
}

// Whether Reflex's boost keeps the GPU's clocks up by default, as the
// ReflexBoost setting starts a run.
pub const REFLEX_BOOST: bool = true;

pub struct ReflexPacer {
    reflex: Reflex,
    // The cap that the driver keeps the frames to, in frames a second.
    rate: f64,
    // Whether Reflex's boost keeps the GPU's clocks up.
    boost: bool,
    // The frame that its markers are for: the frames that it paced, counted
    // from 1, as the markers' frame indices must only go up.
    frame: u32,
    // The frame's token, unless Streamline failed to give it.
    current: Option<Frame>,
    // The window message of PC Latency Stats' ping.
    ping_message: u32,
    // The first failure since the last `check`.
    failure: Option<String>,
}

impl ReflexPacer {
    // Reflex's pacer, with Reflex's low latency mode on, at `rate` frames a
    // second, with boost or without it, or why there's none: Streamline has
    // Reflex on every GPU, but only NVIDIA's have its low latency mode.
    pub fn new(reflex: &Reflex, rate: f64, boost: bool) -> Result<ReflexPacer, String> {
        if !reflex.state()?.low_latency_available {
            return Err("The GPU has no low latency mode, which only NVIDIA's have.".to_string());
        }
        reflex.set_options(Options::capped(rate, boost))?;
        Ok(ReflexPacer {
            reflex: reflex.clone(),
            rate,
            boost,
            frame: 0,
            current: None,
            ping_message: reflex.ping_message()?,
            failure: None,
        })
    }

    // Has the driver keep the frames to `rate` frames a second instead, like
    // after the display's refresh rate changed: only when it changes, as the
    // options last.
    pub fn set_rate(&mut self, rate: f64) {
        if rate != self.rate {
            self.set(rate, self.boost);
        }
    }

    // The cap that the driver keeps the frames to, in frames a second.
    pub fn rate(&self) -> f64 {
        self.rate
    }

    // Has Reflex's boost keep the GPU's clocks up, or not, from the next
    // frame on: only when it changes, as the options last.
    pub fn set_boost(&mut self, boost: bool) {
        if boost != self.boost {
            self.set(self.rate, boost);
        }
    }

    // Whether Reflex's boost keeps the GPU's clocks up.
    pub fn boost(&self) -> bool {
        self.boost
    }

    fn set(&mut self, rate: f64, boost: bool) {
        let set = self.reflex.set_options(Options::capped(rate, boost));
        if set.is_ok() {
            self.rate = rate;
            self.boost = boost;
        }
        self.record(set);
    }

    // The window message that PC Latency Stats' ping comes as, while a tool
    // like PresentMon measures latency, which the window hands on with
    // `pinged`.
    pub fn ping_message(&self) -> u32 {
        self.ping_message
    }

    // PC Latency Stats' ping came before the frame read its input, after
    // `start`: the frame reads the input that came with it, and says so with
    // Marker::PcLatencyPing.
    pub fn pinged(&mut self) {
        self.mark(Marker::PcLatencyPing);
    }

    // The frame's first call, once the GPU and DXGI are ready, before it
    // reads its input: holds the thread until the frame should start, and
    // marks the start of its simulation.
    pub fn start(&mut self) {
        self.frame += 1;
        let frame = self.reflex.frame(self.frame);
        self.current = frame.as_ref().ok().copied();
        self.record(frame.map(|_| ()));
        if let Some(frame) = self.current {
            let slept = self.reflex.sleep(frame);
            self.record(slept);
        }
        self.mark(Marker::SimulationStart);
    }

    // The frame has done what its input does, and its Direct3D calls come
    // next.
    pub fn simulated(&mut self) {
        self.mark(Marker::SimulationEnd);
        self.mark(Marker::RenderSubmitStart);
    }

    // Where the frame is as it presents (see Presenter::present_marked).
    pub fn presenting(&mut self, step: PresentStep) {
        self.mark(match step {
            PresentStep::Submitted => Marker::RenderSubmitEnd,
            PresentStep::Presenting => Marker::PresentStart,
            PresentStep::Presented => Marker::PresentEnd,
        });
    }

    // The frames that it has started.
    pub fn frames(&self) -> u32 {
        self.frame
    }

    // Ok, or the first of its calls to Streamline that failed since the last
    // check, which ends the run.
    pub fn check(&mut self) -> Result<(), String> {
        self.failure.take().map_or(Ok(()), Err)
    }

    fn mark(&mut self, marker: Marker) {
        if let Some(frame) = self.current {
            let marked = self.reflex.mark(frame, marker);
            self.record(marked);
        }
    }

    fn record(&mut self, result: Result<(), String>) {
        if let Err(error) = result {
            self.failure.get_or_insert(error);
        }
    }
}
