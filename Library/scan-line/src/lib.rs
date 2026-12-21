// Which line of a display the scanout is on, and whether it's in the vertical
// blank, from D3DKMTGetScanLine, and the times of the display's refreshes,
// from reading it every few tens of microseconds: when each vertical blank
// started, and when each refresh's first line did, on the performance
// counter. See README.md.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

use windows_bindings_raw::*;

// Where the scanout is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    // The line that it's on, counted from the top of the display. In the
    // vertical blank, it's past the last line, as far as the display's
    // timing goes.
    pub line: u32,
    pub vertical_blank: bool,
}

// A display's scan line, open on the display's adapter until it's dropped.
pub struct ScanLine {
    adapter: D3DKMT_HANDLE,
    source: D3DDDI_VIDEO_PRESENT_SOURCE_ID,
}

impl ScanLine {
    // The scan line of the display that shows `monitor`, by its GDI device
    // name, like \\.\DISPLAY1.
    pub fn open(monitor: HMONITOR) -> Result<ScanLine, String> {
        let mut info = MONITORINFOEXW::default();
        info.base.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if !unsafe { GetMonitorInfoW(monitor, (&raw mut info).cast()) }.as_bool() {
            return Err(format!(
                "Couldn't find the display's device name: {}",
                std::io::Error::last_os_error()
            ));
        }
        let mut open = D3DKMT_OPENADAPTERFROMGDIDISPLAYNAME {
            DeviceName: info.szDevice,
            ..Default::default()
        };
        let status = unsafe { D3DKMTOpenAdapterFromGdiDisplayName(&mut open) };
        if status.is_err() {
            let length = info.szDevice.iter().position(|&c| c == 0).unwrap_or(info.szDevice.len());
            return Err(format!(
                "Couldn't open the adapter of {}: NTSTATUS {:#010X}",
                String::from_utf16_lossy(&info.szDevice[..length]),
                status.0 as u32
            ));
        }
        Ok(ScanLine {
            adapter: open.hAdapter,
            source: open.VidPnSourceId,
        })
    }

    // Where the scanout is now.
    pub fn read(&self) -> Result<Position, String> {
        let mut scan = D3DKMT_GETSCANLINE {
            hAdapter: self.adapter,
            VidPnSourceId: self.source,
            ..Default::default()
        };
        let status = unsafe { D3DKMTGetScanLine(&mut scan) };
        if status.is_err() {
            return Err(format!("Couldn't read the scan line: NTSTATUS {:#010X}", status.0 as u32));
        }
        Ok(Position {
            line: scan.ScanLine,
            vertical_blank: scan.InVerticalBlank != 0,
        })
    }
}

impl Drop for ScanLine {
    fn drop(&mut self) {
        let close = D3DKMT_CLOSEADAPTER { hAdapter: self.adapter };
        let _ = unsafe { D3DKMTCloseAdapter(&close) };
    }
}

// The performance counter's time now.
pub fn now() -> i64 {
    let mut time = 0i64;
    let _ = unsafe { QueryPerformanceCounter((&raw mut time).cast()) };
    time
}

// The performance counter's ticks a second.
pub fn frequency() -> i64 {
    let mut frequency = 0i64;
    let _ = unsafe { QueryPerformanceFrequency((&raw mut frequency).cast()) };
    frequency
}

// Where the scanout was, read at some time from start to nd on the
// performance counter: during a call to D3DKMTGetScanLine, which can take
// far longer than usual if Windows interrupts it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    pub start: i64,
    pub end: i64,
    pub position: Position,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    // The scanout left the last line for the vertical blank.
    BlankStart,
    // It left the vertical blank for the first line, which starts a refresh.
    FirstLine,
}

// An edge, between two readings in a row: at the time halfway from the first's
// start to the second's end, which it's within `uncertainty` of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub edge: Edge,
    pub time: i64,
    pub uncertainty: i64,
}

// Finds the edges in readings that come one after another, in order.
#[derive(Default)]
pub struct Edges {
    last: Option<Reading>,
}

impl Edges {
    pub fn new() -> Edges {
        Edges::default()
    }

    // The edges between the last reading and this one: none, one, or both,
    // if the readings are far enough apart that the scanout left the last line
    // and reached the first between them, or wrapped from one refresh's lines
    // to the next without a reading in the blank.
    pub fn push(&mut self, reading: Reading) -> Vec<Event> {
        let Some(last) = self.last.replace(reading) else {
            return Vec::new();
        };
        let event = |edge| Event {
            edge,
            time: last.start + (reading.end - last.start) / 2,
            uncertainty: (reading.end - last.start + 1) / 2,
        };
        match (last.position.vertical_blank, reading.position.vertical_blank) {
            (false, true) => vec![event(Edge::BlankStart)],
            (true, false) => vec![event(Edge::FirstLine)],
            (false, false) if reading.position.line < last.position.line => {
                vec![event(Edge::BlankStart), event(Edge::FirstLine)]
            }
            _ => Vec::new(),
        }
    }
}

// What a Sampler found.
#[derive(Clone, Debug, Default)]
pub struct Recording {
    pub events: Vec<Event>,
    // When it started and stopped reading.
    pub start: i64,
    pub end: i64,
    pub readings: u64,
    // Readings that D3DKMTGetScanLine failed.
    pub errors: u64,
    // The longest time that an edge could be anywhere in: from a reading's
    // start to the next one's end.
    pub longest_gap: i64,
}

// How long a Sampler waits between reads, in microseconds, without calling
// Windows. Reads back to back hold up the presents of the process that makes
// them: a program that read its own display's scan line so, as it presented
// 100 frames a second with G-SYNC, had a third of its frames late, and the
// display refreshed at fixed times. Any wait, even 5 microseconds, lets them
// through.
pub const READ_GAP_MICROSECONDS: i64 = 20;

// Reads a display's scan line every few tens of microseconds, on a thread of
// its own, which Windows runs before the threads of normal priority, until
// it's stopped, or dropped. It keeps a core busy all the while.
pub struct Sampler {
    stop: Arc<AtomicBool>,
    // None once it's stopped.
    thread: Option<JoinHandle<Recording>>,
}

impl Sampler {
    pub fn start(monitor: HMONITOR) -> Result<Sampler, String> {
        let scan_line = ScanLine::open(monitor)?;
        // Fails here, rather than on the thread, if the display can't be read.
        scan_line.read()?;
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let thread = std::thread::Builder::new()
            .name("Scan line".to_string())
            .spawn(move || sample(&scan_line, &stopped))
            .map_err(|error| format!("Couldn't start the scan line's thread: {error}"))?;
        Ok(Sampler { stop, thread: Some(thread) })
    }

    pub fn stop(mut self) -> Recording {
        self.finish()
    }

    fn finish(&mut self) -> Recording {
        self.stop.store(true, Ordering::Relaxed);
        self.thread.take().and_then(|thread| thread.join().ok()).unwrap_or_default()
    }
}

// A sampler that's dropped, like as an error ends what read it, stops, so
// that it doesn't keep a core busy.
impl Drop for Sampler {
    fn drop(&mut self) {
        self.finish();
    }
}

fn sample(scan_line: &ScanLine, stop: &AtomicBool) -> Recording {
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) };
    let mut recording = Recording {
        start: now(),
        ..Default::default()
    };
    let mut edges = Edges::new();
    let mut last = None;
    let gap = READ_GAP_MICROSECONDS * frequency() / 1_000_000;
    while !stop.load(Ordering::Relaxed) {
        let until = now() + gap;
        while now() < until {
            std::hint::spin_loop();
        }
        let start = now();
        let position = scan_line.read();
        let end = now();
        let Ok(position) = position else {
            recording.errors += 1;
            continue;
        };
        recording.readings += 1;
        if let Some(last) = last {
            recording.longest_gap = recording.longest_gap.max(end - last);
        }
        last = Some(start);
        recording.events.extend(edges.push(Reading { start, end, position }));
    }
    recording.end = now();
    recording
}

// The times between first lines in a row, of refreshes whose first lines are
// both known to within `max_uncertainty`.
pub fn refresh_intervals(events: &[Event], max_uncertainty: i64) -> Vec<i64> {
    let first_lines: Vec<&Event> = events.iter().filter(|event| event.edge == Edge::FirstLine).collect();
    first_lines
        .windows(2)
        .filter(|pair| pair.iter().all(|event| event.uncertainty <= max_uncertainty))
        .map(|pair| pair[1].time - pair[0].time)
        .collect()
}
