// What the programs and the libraries hold in memory. The allocator counts the
// Rust heap alone: DirectWrite, Direct3D and the display driver have heaps of
// their own, which only the process's and the GPU's memory show.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering::Relaxed};

use windows_bindings_raw::*;

use crate::harness::Budget;

static COUNTING: AtomicBool = AtomicBool::new(false);
static ALLOCATIONS: AtomicU64 = AtomicU64::new(0);
static FREES: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicI64 = AtomicI64::new(0);
static PEAK: AtomicI64 = AtomicI64::new(0);

pub struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() {
            allocated(layout.size());
        }
        pointer
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc_zeroed(layout) };
        if !pointer.is_null() {
            allocated(layout.size());
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        freed(layout.size());
        unsafe { System.dealloc(pointer, layout) }
    }

    // Counts as an allocation of the new size and a free of the old one,
    // whether the block moved or not.
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let moved = unsafe { System.realloc(pointer, layout, new_size) };
        if !moved.is_null() {
            freed(layout.size());
            allocated(new_size);
        }
        moved
    }
}

fn allocated(bytes: usize) {
    if !COUNTING.load(Relaxed) {
        return;
    }
    ALLOCATIONS.fetch_add(1, Relaxed);
    BYTES.fetch_add(bytes as u64, Relaxed);
    let live = LIVE.fetch_add(bytes as i64, Relaxed) + bytes as i64;
    PEAK.fetch_max(live, Relaxed);
}

fn freed(bytes: usize) {
    if !COUNTING.load(Relaxed) {
        return;
    }
    FREES.fetch_add(1, Relaxed);
    LIVE.fetch_sub(bytes as i64, Relaxed);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub allocations: u64,
    pub frees: u64,
    pub bytes: u64,
    // Bytes allocated and not yet freed. Negative when work frees what was
    // there before counting started.
    pub live: i64,
    pub peak: i64,
}

pub fn start() {
    COUNTING.store(false, Relaxed);
    ALLOCATIONS.store(0, Relaxed);
    FREES.store(0, Relaxed);
    BYTES.store(0, Relaxed);
    LIVE.store(0, Relaxed);
    PEAK.store(0, Relaxed);
    COUNTING.store(true, Relaxed);
}

pub fn stop() -> Counts {
    let counts = counts();
    COUNTING.store(false, Relaxed);
    counts
}

// Another thread's allocation adds to `LIVE` before it raises `PEAK`, so the
// peak can lag behind for a moment.
pub fn counts() -> Counts {
    let live = LIVE.load(Relaxed);
    Counts {
        allocations: ALLOCATIONS.load(Relaxed),
        frees: FREES.load(Relaxed),
        bytes: BYTES.load(Relaxed),
        live,
        peak: PEAK.load(Relaxed).max(live),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Usage {
    pub name: String,
    pub unit: &'static str,
    pub units: f64,
    pub allocations: f64,
    pub bytes: f64,
    // The most bytes held at once.
    pub peak: i64,
    // The bytes still held at the end: a footprint, or a leak.
    pub kept: i64,
    pub note: String,
}

impl Usage {
    pub fn from_counts(name: &str, unit: &'static str, counts: Counts, units: f64) -> Usage {
        let units = units.max(1.0);
        Usage {
            name: name.to_string(),
            unit,
            units,
            allocations: counts.allocations as f64 / units,
            bytes: counts.bytes as f64 / units,
            peak: counts.peak,
            kept: counts.live,
            note: String::new(),
        }
    }

    pub fn with_note(mut self, note: impl Into<String>) -> Usage {
        self.note = note.into();
        self
    }

    pub fn to_json(&self) -> json::Value {
        json::object([
            ("Name", json::Value::from(self.name.as_str())),
            ("Unit", json::Value::from(self.unit)),
            ("Units", json::Value::from(self.units)),
            ("AllocationsPerUnit", json::Value::from(self.allocations)),
            ("BytesPerUnit", json::Value::from(self.bytes)),
            ("PeakBytes", json::Value::from(self.peak as f64)),
            ("KeptBytes", json::Value::from(self.kept as f64)),
            ("Note", json::Value::from(self.note.as_str())),
        ])
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Video {
    pub name: String,
    // Bytes of the GPU's own memory, and of system memory that it reads across
    // PCIe.
    pub local: u64,
    pub non_local: u64,
    pub note: String,
}

impl Video {
    pub fn to_json(&self) -> json::Value {
        json::object([
            ("Name", json::Value::from(self.name.as_str())),
            ("LocalBytes", json::Value::from(self.local as f64)),
            ("NonLocalBytes", json::Value::from(self.non_local as f64)),
            ("Note", json::Value::from(self.note.as_str())),
        ])
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub heap: Vec<Usage>,
    pub video: Vec<Video>,
}

impl Report {
    pub fn of(heap: Vec<Usage>) -> Report {
        Report { heap, video: Vec::new() }
    }

    pub fn add(&mut self, other: Report) {
        self.heap.extend(other.heap);
        self.video.extend(other.video);
    }
}

// Per run. Allocation counts don't vary the way times do, so one number is
// enough, once the warm-up has filled the caches.
pub fn measure(name: &str, unit: &'static str, budget: Budget, most: usize, mut body: impl FnMut()) -> Usage {
    let (warmup, repeat) = runs(budget, most);
    for _ in 0..warmup {
        body();
    }
    start();
    for _ in 0..repeat {
        body();
    }
    let counts = stop();
    Usage::from_counts(name, unit, counts, repeat as f64)
}

// Returns the value too, so that nothing of it is freed before it's counted.
pub fn held<T>(name: &str, unit: &'static str, make: impl FnOnce() -> T) -> (Usage, T) {
    start();
    let value = make();
    let counts = counts();
    COUNTING.store(false, Relaxed);
    (Usage::from_counts(name, unit, counts, 1.0), value)
}

// How many warm-up runs and counted runs, at most `most` counted.
pub fn runs(budget: Budget, most: usize) -> (usize, usize) {
    if budget.iterations <= 1 {
        return (0, 1);
    }
    (budget.warmup, most.min(budget.iterations).max(1))
}

// The physical memory that the process has now, the most it ever had, and its
// private commit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProcessMemory {
    pub working_set: u64,
    pub peak_working_set: u64,
    pub private_commit: u64,
}

pub fn process_memory() -> ProcessMemory {
    let mut counters = PROCESS_MEMORY_COUNTERS_EX {
        cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..Default::default()
    };
    let ok = unsafe {
        GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut counters as *mut PROCESS_MEMORY_COUNTERS_EX as *mut PROCESS_MEMORY_COUNTERS,
            counters.cb,
        )
    };
    if !ok.as_bool() {
        return ProcessMemory::default();
    }
    ProcessMemory {
        working_set: counters.WorkingSetSize as u64,
        peak_working_set: counters.PeakWorkingSetSize as u64,
        private_commit: counters.PrivateUsage as u64,
    }
}

impl ProcessMemory {
    pub fn to_json(&self) -> json::Value {
        json::object([
            ("WorkingSetBytes", json::Value::from(self.working_set as f64)),
            ("PeakWorkingSetBytes", json::Value::from(self.peak_working_set as f64)),
            ("PrivateCommitBytes", json::Value::from(self.private_commit as f64)),
        ])
    }
}

// In kibibytes.
pub fn table(usage: &[Usage]) -> String {
    let name_width = usage.iter().map(|row| row.name.len()).max().unwrap_or(4).max(9);
    let unit_width = usage.iter().map(|row| row.unit.len()).max().unwrap_or(4).max(4);
    let mut text = format!(
        "{:<name_width$}  {:<unit_width$}  {:>6}  {:>12}  {:>12}  {:>10}  {:>10}  Note\n",
        "Benchmark", "Unit", "Units", "Allocations", "Bytes", "Peak KiB", "Kept KiB"
    );
    for row in usage {
        text += &format!(
            "{:<name_width$}  {:<unit_width$}  {:>6}  {:>12.1}  {:>12.1}  {:>10.1}  {:>10.1}  {}\n",
            row.name,
            row.unit,
            row.units as u64,
            row.allocations,
            row.bytes,
            row.peak as f64 / 1024.0,
            row.kept as f64 / 1024.0,
            row.note
        );
    }
    text
}

// In mebibytes.
pub fn video_table(video: &[Video]) -> String {
    let name_width = video.iter().map(|row| row.name.len()).max().unwrap_or(4).max(9);
    let mut text = format!(
        "{:<name_width$}  {:>10}  {:>14}  Note\n",
        "Benchmark", "Local MiB", "Non-local MiB"
    );
    for row in video {
        text += &format!(
            "{:<name_width$}  {:>10.2}  {:>14.2}  {}\n",
            row.name,
            row.local as f64 / (1024.0 * 1024.0),
            row.non_local as f64 / (1024.0 * 1024.0),
            row.note
        );
    }
    text
}
