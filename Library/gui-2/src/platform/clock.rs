// Windows' performance counter (QPC), which input, frames and the display's
// flips are all timed on.

use std::sync::OnceLock;

use windows_bindings_raw::{QueryPerformanceCounter, QueryPerformanceFrequency};

pub fn now() -> i64 {
    let mut value = 0i64;
    unsafe {
        let _ = QueryPerformanceCounter((&raw mut value).cast());
    }
    value
}

// Ticks a second, which never changes while Windows runs.
pub fn frequency() -> i64 {
    static FREQUENCY: OnceLock<i64> = OnceLock::new();
    *FREQUENCY.get_or_init(|| {
        let mut value = 0i64;
        unsafe {
            let _ = QueryPerformanceFrequency((&raw mut value).cast());
        }
        value.max(1)
    })
}

pub fn milliseconds(ticks: i64) -> f64 {
    ticks as f64 * 1000.0 / frequency() as f64
}

pub fn seconds(ticks: i64) -> f64 {
    ticks as f64 / frequency() as f64
}

pub fn ticks_from_microseconds(microseconds: i64) -> i64 {
    (microseconds as i128 * frequency() as i128 / 1_000_000) as i64
}

pub fn microseconds_from_ticks(ticks: i64) -> i64 {
    (ticks as i128 * 1_000_000 / frequency() as i128) as i64
}
