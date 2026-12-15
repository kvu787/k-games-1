// NVIDIA Reflex's frame pacer, FramePacer::Reflex (see
// Documentation/FramePacer.md and Library/reflex). On every pass, the main
// loop has the driver's sleep mode follow Ctrl+Shift+Alt+F9: low latency, at
// the same cap as KGames' pacer, NVIDIA's for G-SYNC, while Reflex's pacer is
// switched on, and off otherwise, so that the driver holds frames as it would
// without Reflex while the other pacers are. While it's on, each frame starts
// once the GPU and DXGI are ready, as without a pacer, and then the driver
// holds the thread in NvAPI_D3D_Sleep until the frame can start late enough
// that it doesn't wait for NVIDIA's limiter after it reads its input: the
// limiter's wait moves from Present to before the input. Then the frame says
// where it is with Reflex's markers: its simulation, the input and what it
// does, its Direct3D calls, and its Present.
//
// The driver's functions fail only without NVIDIA's driver or GPU, so the
// first failure stops Reflex for the rest of the run, which the PerfBar says
// as `no Reflex` (see Pacing::NoReflex).

use graphics::PresentStep;
use reflex::{Marker, Reflex, SleepMode};
use windows_api_raw::ID3D12Device;

pub struct ReflexPacer {
    reflex: Reflex,
    // The sleep mode that the driver has from it.
    mode: SleepMode,
    // The frame that its markers are for: the frames that it paced, counted
    // from 1, as the markers' frame numbers must only go up.
    frame: u64,
    // The driver's first failure, which stops it.
    failure: Option<String>,
}

impl ReflexPacer {
    // Reflex for the device, with the driver's sleep mode as it starts, off,
    // or why there's no Reflex.
    pub fn new(device: &ID3D12Device) -> Result<ReflexPacer, String> {
        Ok(ReflexPacer {
            reflex: Reflex::new(device)?,
            mode: SleepMode::OFF,
            frame: 0,
            failure: None,
        })
    }

    // Has the driver keep the frames' latency low, at most `rate` frames a
    // second, or switches Reflex off with None: only when that changes, as
    // the sleep mode lasts.
    pub fn set_rate(&mut self, rate: Option<f64>) {
        let mode = rate.map_or(SleepMode::OFF, SleepMode::capped);
        if mode == self.mode {
            return;
        }
        let set = self.reflex.set_sleep_mode(mode);
        if set.is_ok() {
            self.mode = mode;
        }
        self.record(set);
    }

    // Whether it paces the frames: the driver keeps their latency low, as
    // `set_rate` had it.
    pub fn paces(&self) -> bool {
        self.mode.low_latency
    }

    // The frame's first call, once the GPU and DXGI are ready, before it
    // reads its input: holds the thread until the frame should start, and
    // marks the start of its simulation.
    pub fn start(&mut self) {
        let slept = self.reflex.sleep();
        self.record(slept);
        self.frame += 1;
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
    pub fn frames(&self) -> u64 {
        self.frame
    }

    // The driver's first failure, once, on which the main loop stops Reflex.
    pub fn take_failure(&mut self) -> Option<String> {
        self.failure.take()
    }

    fn mark(&mut self, marker: Marker) {
        let marked = self.reflex.mark(self.frame, marker);
        self.record(marked);
    }

    fn record(&mut self, result: Result<(), String>) {
        if let Err(error) = result {
            self.failure.get_or_insert(error);
        }
    }
}
