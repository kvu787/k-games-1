// NVIDIA Reflex's frame pacer, through NVIDIA Streamline. The driver holds the
// thread in slReflexSleep until the frame can start late enough that it doesn't
// wait for NVIDIA's limiter after it reads its input. Every frame must sleep
// and mark where it is with PC Latency's markers, as NVIDIA asks.
//
// Reflex's boost keeps the GPU in its highest power state, at the cost of
// power. Without it, a GPU with little to draw stays in a lower one, and some
// frames come late.

use graphics::PresentStep;
use streamline::{Frame, Marker, Options, Reflex};

// NVIDIA's cap for G-SYNC with vertical sync, in frames a second.
// `refresh_rate` is in Hz, as Windows says it, not rounded. NVIDIA doesn't
// publish the formula, which its Reflex and Ultra Low Latency modes are said to
// use. It's rounded down because NVIDIA's Max Frame Rate takes whole numbers.
pub fn capped_rate(refresh_rate: f64) -> f64 {
    (refresh_rate - refresh_rate * refresh_rate / 3600.0).floor()
}

pub const REFLEX_BOOST: bool = true;

pub struct ReflexPacer {
    reflex: Reflex,
    // In frames a second.
    rate: f64,
    boost: bool,
    // Counted from 1, as the markers' frame indices must only go up.
    frame: u32,
    // None if Streamline failed to give it.
    current: Option<Frame>,
    ping_message: u32,
    // The first failure since the last `check`.
    failure: Option<String>,
}

impl ReflexPacer {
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

    pub fn set_rate(&mut self, rate: f64) {
        if rate != self.rate {
            self.set(rate, self.boost);
        }
    }

    pub fn rate(&self) -> f64 {
        self.rate
    }

    // Takes effect from the next frame.
    pub fn set_boost(&mut self, boost: bool) {
        if boost != self.boost {
            self.set(self.rate, boost);
        }
    }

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

    // The window message that PC Latency Stats' ping comes as, which the window
    // hands on with `pinged`.
    pub fn ping_message(&self) -> u32 {
        self.ping_message
    }

    // The ping came before the frame reads its input, after `start`.
    pub fn pinged(&mut self) {
        self.mark(Marker::PcLatencyPing);
    }

    // The frame's first call, once the GPU and DXGI are ready, before it reads
    // its input. Holds the thread until the frame should start.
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

    // The frame's Direct3D calls come next.
    pub fn simulated(&mut self) {
        self.mark(Marker::SimulationEnd);
        self.mark(Marker::RenderSubmitStart);
    }

    pub fn presenting(&mut self, step: PresentStep) {
        self.mark(match step {
            PresentStep::Submitted => Marker::RenderSubmitEnd,
            PresentStep::Presenting => Marker::PresentStart,
            PresentStep::Presented => Marker::PresentEnd,
        });
    }

    pub fn frames(&self) -> u32 {
        self.frame
    }

    // The first failure since the last check, which must end the run.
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
