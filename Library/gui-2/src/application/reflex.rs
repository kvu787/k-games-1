// NVIDIA Reflex's frame pacer, FramePacer::Reflex, through NVIDIA Streamline
// (see Documentation/FramePacer.md and Library/streamline). On every pass,
// the main loop has Reflex's options follow Ctrl+Shift+Alt+F9: low latency,
// at the same cap as KGames' pacer, NVIDIA's for G-SYNC, while Reflex's pacer
// is switched on, and off otherwise, so that the driver holds frames as it
// would without Reflex while the other pacers are. While it's on, each frame
// starts once the GPU and DXGI are ready, as without a pacer, and then the
// driver holds the thread in slReflexSleep until the frame can start late
// enough that it doesn't wait for NVIDIA's limiter after it reads its input:
// the limiter's wait moves from Present to before the input. Then the frame
// says where it is with PC Latency's markers, which go to the driver and to
// PC Latency Stats' ETW events: its simulation, the input and what it does,
// its Direct3D calls, and its Present.
//
// NVIDIA asks programs to sleep and mark every frame, whether Reflex's low
// latency mode is on or not, for the latency stats. KGames sleeps and marks
// only the frames that Reflex's pacer paces, so that the frames of no pacer
// and of KGames' own are as they'd be without Reflex.
//
// Streamline's functions fail only without NVIDIA's driver or GPU, so the
// first failure stops Reflex for the rest of the run, which the PerfBar says
// as `no Reflex` (see Pacing::NoReflex).

use graphics::PresentStep;
use streamline::{Frame, Marker, Options, Reflex};

pub struct ReflexPacer {
    reflex: Reflex,
    // The options that Streamline has from it.
    options: Options,
    // The frame that its markers are for: the frames that it paced, counted
    // from 1, as the markers' frame indices must only go up.
    frame: u32,
    // The frame's token, unless Streamline failed to give it.
    current: Option<Frame>,
    // The window message of PC Latency Stats' ping.
    ping_message: u32,
    // Whether the ping came since the last frame started.
    pinged: bool,
    // The first failure, which stops it.
    failure: Option<String>,
}

impl ReflexPacer {
    // Reflex's pacer, with Reflex off, as NVIDIA asks programs to set its
    // options once at least, or why there's no Reflex's pacer: Streamline
    // has Reflex on every GPU, but only NVIDIA's have its low latency mode.
    pub fn new(reflex: &Reflex) -> Result<ReflexPacer, String> {
        if !reflex.state()?.low_latency_available {
            return Err("The GPU has no low latency mode, which only NVIDIA's have.".to_string());
        }
        reflex.set_options(Options::OFF)?;
        Ok(ReflexPacer {
            reflex: reflex.clone(),
            options: Options::OFF,
            frame: 0,
            current: None,
            ping_message: reflex.ping_message()?,
            pinged: false,
            failure: None,
        })
    }

    // Has the driver keep the frames' latency low, at most `rate` frames a
    // second, or switches Reflex off with None: only when that changes, as
    // the options last.
    pub fn set_rate(&mut self, rate: Option<f64>) {
        let options = rate.map_or(Options::OFF, Options::capped);
        if options == self.options {
            return;
        }
        let set = self.reflex.set_options(options);
        if set.is_ok() {
            self.options = options;
        }
        self.record(set);
    }

    // Whether it paces the frames: the driver keeps their latency low, as
    // `set_rate` had it.
    pub fn paces(&self) -> bool {
        self.options.low_latency
    }

    // The window message that PC Latency Stats' ping comes as, while a tool
    // like PresentMon measures latency, which the window hands on with
    // `pinged`.
    pub fn ping_message(&self) -> u32 {
        self.ping_message
    }

    // PC Latency Stats' ping came: the next frame that it paces reads the
    // input that came with it, and says so with Marker::PcLatencyPing.
    pub fn pinged(&mut self) {
        self.pinged = self.paces();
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
        if std::mem::take(&mut self.pinged) {
            self.mark(Marker::PcLatencyPing);
        }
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

    // The first failure, once, on which the main loop stops Reflex.
    pub fn take_failure(&mut self) -> Option<String> {
        self.failure.take()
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
