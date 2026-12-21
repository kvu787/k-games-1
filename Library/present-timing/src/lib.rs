// When each of a process's presents reached the screen, by PresentMon's rules.

mod decoder;
pub mod events;
mod session;
pub mod tracker;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use windows_bindings_raw::QueryPerformanceFrequency;

pub use crate::decoder::Decoder;
pub use crate::session::file_clock;

use crate::session::Session;
use crate::tracker::Tracker;

// How a present got to the screen, with PresentMon's name for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PresentMode {
    // "Other": its events didn't say.
    #[default]
    Unknown,
    // "Hardware: Legacy Flip": the display showed the buffer of a process in
    // fullscreen exclusive mode. DWM's own frames go this way too.
    LegacyFlip,
    // "Hardware: Legacy Copy to front buffer": the same, but the process copied
    // its buffer into the one that the display showed.
    LegacyCopy,
    // "Hardware: Independent Flip": the display took a flip model swap chain's
    // buffer, without DWM.
    IndependentFlip,
    // "Hardware Composed: Independent Flip": the same, on an overlay plane.
    OverlayPlane,
    // "Composed: Flip": DWM drew the buffer into its own frame.
    ComposedFlip,
    // "Composed: Copy with GPU GDI": DWM drew a bitblt model swap chain's
    // buffer, copied on the GPU, into its own frame.
    ComposedGpuCopy,
    // "Composed: Copy with CPU GDI": the same, copied on the CPU.
    ComposedCpuCopy,
}

impl PresentMode {
    pub const ALL: [PresentMode; 8] = [
        PresentMode::Unknown,
        PresentMode::LegacyFlip,
        PresentMode::LegacyCopy,
        PresentMode::IndependentFlip,
        PresentMode::OverlayPlane,
        PresentMode::ComposedFlip,
        PresentMode::ComposedGpuCopy,
        PresentMode::ComposedCpuCopy,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            PresentMode::Unknown => "Unknown",
            PresentMode::LegacyFlip => "Legacy flip",
            PresentMode::LegacyCopy => "Legacy copy",
            PresentMode::IndependentFlip => "Independent flip",
            PresentMode::OverlayPlane => "Overlay plane",
            PresentMode::ComposedFlip => "Composed flip",
            PresentMode::ComposedGpuCopy => "Composed GPU copy",
            PresentMode::ComposedCpuCopy => "Composed CPU copy",
        }
    }
}

// Times are in the performance counter's ticks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Present {
    // When the Present call started.
    pub start: i64,
    pub thread: u32,
    // The swap chain's address for DXGI and Direct3D 9, or for other APIs, the
    // overlay plane's source and layer, or 0 if the events didn't say.
    pub swap_chain: u64,
    pub mode: PresentMode,
    pub tearing: bool,
    // When the display took it. None if it never did, like when a newer one
    // replaced it.
    pub screen: Option<i64>,
    // How much later than the kernel's flip NVIDIA's driver said it would flip.
    // `screen` includes it.
    pub flip_delay: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartError {
    AccessDenied,
    Failed(String),
}

impl std::fmt::Display for StartError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            StartError::AccessDenied => write!(formatter, "reading ETW's events needs the Performance Log Users group"),
            StartError::Failed(message) => write!(formatter, "{message}"),
        }
    }
}

pub struct PresentTiming {
    _session: Session,
    presents: Arc<Mutex<Vec<Present>>>,
    corrector: Corrector,
}

impl PresentTiming {
    // `name` is the program's, for the ETW session's name.
    pub fn start(name: &str, process: u32) -> Result<PresentTiming, StartError> {
        let presents = Arc::new(Mutex::new(Vec::new()));
        let output = presents.clone();
        let mut decoder = Decoder::default();
        let mut tracker = Tracker::new(process);
        let session = Session::start(
            name,
            Box::new(move |record| {
                if let Some(event) = events::decode(&mut decoder, record) {
                    tracker.handle(&event);
                    let known = tracker.take();
                    if !known.is_empty() {
                        output.lock().unwrap().extend(known);
                    }
                }
            }),
        )?;
        Ok(PresentTiming {
            _session: session,
            presents,
            corrector: Corrector::default(),
        })
    }

    // The presents whose fate became known since the last call, in the order
    // they started.
    pub fn take(&mut self) -> Vec<Present> {
        let presents = std::mem::take(&mut *self.presents.lock().unwrap());
        self.corrector.correct(presents)
    }
}

// The process's presents in a trace file, and the performance counter's
// frequency on the computer that saved it.
pub fn read_file(path: &std::path::Path, process: u32) -> Result<(Vec<Present>, i64), String> {
    let presents = Arc::new(Mutex::new(Vec::new()));
    let output = presents.clone();
    let mut decoder = Decoder::default();
    let mut tracker = Tracker::new(process);
    let frequency = session::read_file(
        path,
        Box::new(move |record| {
            if let Some(event) = events::decode(&mut decoder, record) {
                tracker.handle(&event);
                output.lock().unwrap().extend(tracker.take());
            }
        }),
    )?;
    let presents = std::mem::take(&mut *presents.lock().unwrap());
    Ok((Corrector::default().correct(presents), frequency))
}

// As PresentMon's console does (SwapChainCoreState), puts a present that
// NVIDIA's flip delay would put on the screen before the last one of the same
// swap chain on the screen with that one.
#[derive(Default)]
pub struct Corrector {
    last: HashMap<u64, Last>,
}

#[derive(Clone, Copy, Default)]
struct Last {
    screen: i64,
    flip_delay: i64,
    start: i64,
}

impl Corrector {
    pub fn correct(&mut self, mut presents: Vec<Present>) -> Vec<Present> {
        presents.sort_by_key(|present| present.start);
        for present in &mut presents {
            let Some(screen) = present.screen else {
                continue;
            };
            let last = self.last.entry(present.swap_chain).or_default();
            if present.start == last.start {
                continue;
            }
            let mut screen = screen;
            if last.flip_delay != 0 && last.screen > screen {
                present.flip_delay += last.screen - screen;
                screen = last.screen;
                present.screen = Some(screen);
            }
            *last = Last {
                screen,
                flip_delay: present.flip_delay,
                start: present.start,
            };
        }
        presents
    }
}

// Ticks a second.
pub fn frequency() -> i64 {
    static FREQUENCY: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    *FREQUENCY.get_or_init(|| {
        let mut value = 0i64;
        unsafe {
            let _ = QueryPerformanceFrequency((&raw mut value).cast());
        }
        value.max(1)
    })
}
