// What the PerfBar shows: the frame rate, and each reading's input latency,
// from when Windows got the device's report to when the display took the first
// frame that shows it, as PresentMon times it. The readings of a frame that
// never reaches the screen count with the next one that does.

use std::collections::VecDeque;

use present_timing::{Present, PresentMode, PresentTiming, StartError};

use crate::platform::clock;

// How far back the stats look.
pub const WINDOW_SECONDS: f64 = 1.0;
// How long to wait for a present's events before taking it as lost: ETW's
// flush timer can hand them over up to 2 seconds late.
const LATE_SECONDS: f64 = 5.0;
// How far before a frame's Present call its present can start.
const MATCH_SECONDS: f64 = 0.005;

// An immediate flip tears without a variable refresh rate, but not with
// G-SYNC, which starts a new refresh for the frame.
const IMMEDIATE: &str = "immediate";
const AT_REFRESH: &str = "at refresh";
// The fields' widths, in characters.
const RATE_WIDTH: usize = 8;
const MILLISECONDS_WIDTH: usize = 7;
const MODE_WIDTH: usize = {
    let mut width = 0;
    let mut index = 0;
    while index < PresentMode::ALL.len() {
        let name = PresentMode::ALL[index].name();
        if name.len() > width {
            width = name.len();
        }
        index += 1;
    }
    width
};
const FLIP_WIDTH: usize = AT_REFRESH.len();
pub(crate) const SEPARATOR: &str = " | ";

#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    // When each reading that the frame took came, in the counter's ticks.
    pub inputs: Vec<i64>,
    // Right before the frame's Present call.
    pub present: i64,
}

struct Sample {
    // When the display took the frame, and the latency, in the counter's ticks.
    screen: i64,
    latency: i64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum LatencyState {
    // Before the first frame's present is known.
    #[default]
    Starting,
    // Why.
    Unavailable(String),
    Measuring,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Summary {
    pub frames_per_second: f64,
    // Milliseconds, the mean.
    pub frame_time: f64,
    pub latency: LatencyState,
    // The mean is in milliseconds.
    pub samples: usize,
    pub mean: f64,
    // How the newest frame on the screen got there.
    pub mode: PresentMode,
    pub immediate: bool,
    // The PerfBar's text. `note`, why there's no input latency, goes last, so
    // that the stats before it stay in their columns.
    pub stats: Vec<Run>,
    pub note: Vec<Run>,
}

// A label or a value. It's as many characters wide whatever the stats are, so
// that they stay in their columns.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub text: String,
    pub value: bool,
}

#[derive(Default)]
struct Runs(Vec<Run>);

impl Runs {
    fn label(&mut self, text: &str) {
        match self.0.last_mut() {
            Some(run) if !run.value => run.text.push_str(text),
            _ => self.0.push(Run { text: text.to_string(), value: false }),
        }
    }

    fn value(&mut self, text: String) {
        self.0.push(Run { text, value: true });
    }
}

// Right-aligned. A dash if it isn't known, and #s if it's too wide, as in a
// spreadsheet's cell.
fn number(value: Option<f64>, decimals: usize, width: usize) -> String {
    let text = match value {
        Some(value) => format!("{value:>width$.decimals$}"),
        None => format!("{:>width$}", "-"),
    };
    if text.len() > width { "#".repeat(width) } else { text }
}

// Left-aligned, and cut short if it's too wide. A dash if it isn't known.
fn words(value: Option<&str>, width: usize) -> String {
    format!("{:<width$.width$}", value.unwrap_or("-"))
}

impl Summary {
    fn word(&mut self) {
        let frames = self.frames_per_second > 0.0;
        let measuring = self.latency == LatencyState::Measuring;
        let latency = measuring && self.samples > 0;
        let rate = |value: f64, known: bool| number(known.then_some(value), 2, RATE_WIDTH);
        let time = |value: f64, known: bool| number(known.then_some(value), 2, MILLISECONDS_WIDTH);

        let mut stats = Runs::default();
        stats.label("FPS = ");
        stats.value(rate(self.frames_per_second, frames));
        stats.label(SEPARATOR);
        stats.label("Input latency = ");
        stats.value(time(self.mean, latency));
        stats.label(" ms");
        stats.label(SEPARATOR);
        stats.label("Lookback = ");
        stats.value(format!("{WINDOW_SECONDS}"));
        stats.label(" s");
        stats.label(SEPARATOR);
        stats.label("Mode = ");
        stats.value(words(measuring.then_some(self.mode.name()), MODE_WIDTH));
        stats.label(SEPARATOR);
        stats.label("Flip = ");
        stats.value(words(measuring.then_some(if self.immediate { IMMEDIATE } else { AT_REFRESH }), FLIP_WIDTH));
        self.stats = stats.0;

        let mut note = Runs::default();
        let reason = match &self.latency {
            LatencyState::Unavailable(reason) => Some(reason.as_str()),
            LatencyState::Starting => Some("starting"),
            LatencyState::Measuring => None,
        };
        if let Some(reason) = reason {
            note.label(SEPARATOR);
            note.label("Input latency = ");
            note.value(reason.to_string());
        }
        self.note = note.0;
    }
}

enum Source {
    Timing(PresentTiming),
    // From `known`, for tests.
    Given,
    Unavailable(String),
}

pub struct Performance {
    source: Source,
    // When frames started, in seconds.
    frame_times: VecDeque<f64>,
    // Frames whose presents aren't known yet, oldest first.
    presented: VecDeque<Frame>,
    // The readings of frames that didn't reach the screen.
    carried: Vec<i64>,
    samples: VecDeque<Sample>,
    // The samples' latencies added up.
    total: i64,
    mode: PresentMode,
    immediate: bool,
    known: bool,
    summary: Summary,
}

impl Performance {
    pub fn measure(name: &str) -> Performance {
        let source = match PresentTiming::start(name, std::process::id()) {
            Ok(timing) => Source::Timing(timing),
            Err(StartError::AccessDenied) => Source::Unavailable("needs the Performance Log Users group".to_string()),
            Err(StartError::Failed(message)) => Source::Unavailable(format!("unavailable: {message}")),
        };
        Performance::new(source)
    }

    pub fn without_latency(reason: &str) -> Performance {
        Performance::new(Source::Unavailable(reason.to_string()))
    }

    pub fn given() -> Performance {
        Performance::new(Source::Given)
    }

    fn new(source: Source) -> Performance {
        Performance {
            source,
            frame_times: VecDeque::new(),
            presented: VecDeque::new(),
            carried: Vec::new(),
            samples: VecDeque::new(),
            total: 0,
            mode: PresentMode::Unknown,
            immediate: false,
            known: false,
            summary: Summary::default(),
        }
    }

    pub fn frame_started(&mut self, time: f64) {
        self.frame_times.push_back(time);
        while self.frame_times.front().is_some_and(|start| *start < time - WINDOW_SECONDS) {
            self.frame_times.pop_front();
        }
    }

    pub fn presented(&mut self, frame: Frame) {
        if !matches!(self.source, Source::Unavailable(_)) {
            self.presented.push_back(frame);
        }
    }

    // In the order they started.
    pub fn known(&mut self, presents: Vec<Present>) {
        for present in presents {
            self.present(present);
        }
    }

    pub fn update(&mut self) {
        self.update_at(clock::now());
    }

    // With the counter's ticks now given, for benchmarks, whose made-up frames
    // come faster than the counter goes.
    pub fn update_at(&mut self, now: i64) {
        if let Source::Timing(timing) = &mut self.source {
            let presents = timing.take();
            self.known(presents);
        }
        let late = now - (LATE_SECONDS * clock::frequency() as f64) as i64;
        // Frames whose presents never came, as ETW can lose events, and
        // readings that no frame has shown since.
        while self.presented.front().is_some_and(|frame| frame.present < late) {
            self.presented.pop_front();
        }
        self.carried.retain(|input| *input >= late);
        let oldest = now - (WINDOW_SECONDS * clock::frequency() as f64) as i64;
        while let Some(sample) = self.samples.pop_front_if(|sample| sample.screen <= oldest) {
            self.total -= sample.latency;
        }
        self.summary = self.summarize();
    }

    pub fn summary(&self) -> &Summary {
        &self.summary
    }

    fn present(&mut self, present: Present) {
        let slack = (MATCH_SECONDS * clock::frequency() as f64) as i64;
        while self.presented.front().is_some_and(|frame| frame.present < present.start - slack) {
            self.presented.pop_front();
        }
        // A present starts in its frame's Present call, so it's of the last
        // frame whose call came before it. Otherwise a frame that no present
        // came for, like the first, would take the next frame's.
        while self.presented.get(1).is_some_and(|next| next.present <= present.start) {
            self.presented.pop_front();
        }
        // If every frame's call came after it, it isn't the main loop's.
        let Some(frame) = self.presented.pop_front_if(|frame| frame.present <= present.start) else {
            return;
        };
        self.known = true;
        let Some(screen) = present.screen else {
            self.carried.extend(frame.inputs);
            return;
        };
        self.mode = present.mode;
        // PresentTiming calls an immediate flip tearing, as PresentMon does.
        self.immediate = present.tearing;
        for input in self.carried.drain(..).chain(frame.inputs) {
            let latency = screen - input;
            self.samples.push_back(Sample { screen, latency });
            self.total += latency;
        }
    }

    fn summarize(&self) -> Summary {
        let mut summary = Summary::default();
        if let (Some(first), Some(last)) = (self.frame_times.front(), self.frame_times.back()) {
            let count = self.frame_times.len() - 1;
            if count > 0 && last > first {
                summary.frames_per_second = count as f64 / (last - first);
                summary.frame_time = (last - first) * 1000.0 / count as f64;
            }
        }
        summary.latency = match &self.source {
            Source::Unavailable(reason) => LatencyState::Unavailable(reason.clone()),
            _ if !self.known => LatencyState::Starting,
            _ => LatencyState::Measuring,
        };
        summary.mode = self.mode;
        summary.immediate = self.immediate;
        summary.samples = self.samples.len();
        if !self.samples.is_empty() {
            summary.mean = clock::milliseconds(self.total) / self.samples.len() as f64;
        }
        summary.word();
        summary
    }
}
