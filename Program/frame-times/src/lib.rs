use std::fmt::Write;

use present_timing::{Present, PresentMode};
use scan_line::{Edge, Event, refresh_intervals};
use windows_bindings_raw::{
    CloseHandle, CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};

pub const USAGE: &str = "FrameTimes <process name or ID> [--seconds N] [--scan-line <display>]";

pub const DEFAULT_SECONDS: f64 = 10.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    // The exe's name, with or without ".exe", or the process's ID.
    pub process: String,
    pub seconds: f64,
    // The identifier of the display whose scan line to check against.
    pub scan_line: Option<String>,
}

pub fn parse_arguments(arguments: &[String]) -> Result<Options, String> {
    let mut process = None;
    let mut seconds = DEFAULT_SECONDS;
    let mut scan_line = None;
    let mut arguments = arguments.iter();
    while let Some(argument) = arguments.next() {
        if argument == "--seconds" {
            let value = arguments.next().ok_or("--seconds needs a number of seconds after it.")?;
            seconds = match value.parse::<f64>() {
                Ok(value) if value.is_finite() && value > 0.0 => value,
                _ => return Err(format!("--seconds needs a number of seconds above 0, not {value}.")),
            };
        } else if argument == "--scan-line" {
            let value = arguments.next().ok_or("--scan-line needs a display's identifier after it.")?;
            scan_line = Some(value.clone());
        } else if argument.starts_with("--") {
            return Err(format!("Unknown option: {argument}. The options are --seconds and --scan-line."));
        } else if let Some(first) = &process {
            return Err(format!("Name one process, not both {first} and {argument}."));
        } else {
            process = Some(argument.clone());
        }
    }
    let process = process.ok_or("Name the process to measure, by its exe's name or its ID.")?;
    Ok(Options {
        process,
        seconds,
        scan_line,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Process {
    pub id: u32,
    pub name: String,
}

pub fn processes() -> Result<Vec<Process>, String> {
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS as u32, 0);
        // INVALID_HANDLE_VALUE.
        if snapshot as isize == -1 {
            return Err(format!("Couldn't list the processes: {}", std::io::Error::last_os_error()));
        }
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut list = Vec::new();
        let mut more = Process32FirstW(snapshot, &mut entry).as_bool();
        while more {
            let name = &entry.szExeFile;
            let length = name.iter().position(|&character| character == 0).unwrap_or(name.len());
            list.push(Process {
                id: entry.th32ProcessID,
                name: String::from_utf16_lossy(&name[..length]),
            });
            more = Process32NextW(snapshot, &mut entry).as_bool();
        }
        let _ = CloseHandle(snapshot);
        Ok(list)
    }
}

pub fn find_process(query: &str, processes: &[Process]) -> Result<Process, String> {
    if let Ok(id) = query.parse::<u32>() {
        return processes
            .iter()
            .find(|process| process.id == id)
            .cloned()
            .ok_or_else(|| format!("No process has the ID {id}."));
    }
    let wanted = query.to_lowercase();
    let found: Vec<&Process> = processes
        .iter()
        .filter(|process| {
            let name = process.name.to_lowercase();
            name == wanted || name.strip_suffix(".exe") == Some(wanted.as_str())
        })
        .collect();
    match found.as_slice() {
        [] => Err(format!("No process is named {query}.")),
        [process] => Ok((*process).clone()),
        _ => {
            let ids: Vec<String> = found.iter().map(|process| process.id.to_string()).collect();
            Err(format!(
                "{} processes are named {}: {}. Name the one to measure by its ID.",
                found.len(),
                found[0].name,
                ids.join(", ")
            ))
        }
    }
}

// Milliseconds from each frame on the screen to the next. Presents that never
// reached the screen don't count.
pub fn frame_times(presents: &[Present], frequency: i64) -> Vec<f64> {
    let mut screens: Vec<i64> = presents.iter().filter_map(|present| present.screen).collect();
    screens.sort_unstable();
    screens
        .windows(2)
        .map(|pair| (pair[1] - pair[0]) as f64 * 1000.0 / frequency as f64)
        .collect()
}

pub fn mean(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    Some(values.iter().sum::<f64>() / values.len() as f64)
}

fn sorted(values: &[f64]) -> Vec<f64> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted
}

pub fn median(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let sorted = sorted(values);
    let middle = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        Some(sorted[middle])
    } else {
        Some((sorted[middle - 1] + sorted[middle]) / 2.0)
    }
}

// The nearest-rank percentile.
pub fn percentile(values: &[f64], percent: f64) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let sorted = sorted(values);
    // Multiplying first keeps whole ranks whole.
    let rank = (percent * sorted.len() as f64 / 100.0).ceil() as usize;
    Some(sorted[rank.clamp(1, sorted.len()) - 1])
}

pub fn maximum(values: &[f64]) -> Option<f64> {
    values.iter().copied().max_by(f64::total_cmp)
}

pub fn stutters(frame_times: &[f64]) -> usize {
    let Some(median) = median(frame_times) else {
        return 0;
    };
    frame_times.iter().filter(|&&time| time > 2.0 * median).count()
}

// A tie goes to the mode that came first.
pub fn most_common_mode(presents: &[Present]) -> Option<PresentMode> {
    let mut counts: Vec<(PresentMode, usize)> = Vec::new();
    for present in presents.iter().filter(|present| present.screen.is_some()) {
        match counts.iter_mut().find(|(mode, _)| *mode == present.mode) {
            Some((_, count)) => *count += 1,
            None => counts.push((present.mode, 1)),
        }
    }
    let mut most: Option<(PresentMode, usize)> = None;
    for (mode, count) in counts {
        if most.is_none_or(|(_, most_count)| count > most_count) {
            most = Some((mode, count));
        }
    }
    most.map(|(mode, _)| mode)
}

// Times are in milliseconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Summary {
    pub frames: usize,
    pub frames_per_second: f64,
    pub mean: f64,
    pub median: f64,
    pub percentile_99: f64,
    pub maximum: f64,
    pub stutters: usize,
    pub mode: PresentMode,
}

// None if fewer than two of the presents reached the screen.
pub fn summarize(presents: &[Present], frequency: i64) -> Option<Summary> {
    let times = frame_times(presents, frequency);
    let mean = mean(&times)?;
    Some(Summary {
        frames: times.len(),
        frames_per_second: if mean > 0.0 { 1000.0 / mean } else { 0.0 },
        mean,
        median: median(&times)?,
        percentile_99: percentile(&times, 99.0)?,
        maximum: maximum(&times)?,
        stutters: stutters(&times),
        mode: most_common_mode(presents)?,
    })
}

pub fn report(summary: &Summary) -> String {
    let lines = [
        ("Frames", summary.frames.to_string()),
        ("Frames a second", format!("{:.1}", summary.frames_per_second)),
        ("Mean", format!("{:.2} ms", summary.mean)),
        ("Median", format!("{:.2} ms", summary.median)),
        ("99th percentile", format!("{:.2} ms", summary.percentile_99)),
        ("Maximum", format!("{:.2} ms", summary.maximum)),
        (
            "Stutters",
            format!("{}, frames over twice the median ({:.2} ms)", summary.stutters, 2.0 * summary.median),
        ),
        ("Present mode", summary.mode.name().to_string()),
    ];
    let mut text = String::new();
    for (label, value) in lines {
        let _ = writeln!(text, "  {label:<17}{value}");
    }
    text
}

// The most that a first line's uncertainty can be, for the screen times before
// it to be checked, as a fraction of a second: 50 microseconds.
const SHARP: i64 = 20_000;
// The same for a vertical blank's start: 0.25 ms, as the display's interrupt
// there often holds up the reading that would see it.
const BLURRY: i64 = 4_000;
// How long before the vertical blank's earliest start a screen time still
// counts as at its refresh: 0.1 ms, more than the readings' error, and far less
// than a wrong time is early by.
const MARGIN: i64 = 10_000;

// In milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spread {
    pub median: f64,
    // The 5th and 95th percentiles.
    pub low: f64,
    pub high: f64,
}

impl Spread {
    pub fn of(values: &[f64]) -> Option<Spread> {
        Some(Spread {
            median: median(values)?,
            low: percentile(values, 5.0)?,
            high: percentile(values, 95.0)?,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScanLineSummary {
    pub refreshes: usize,
    // The median, in milliseconds.
    pub refresh_interval: Option<f64>,
    // In the vertical blank before a refresh's first line, where the display
    // takes a frame without tearing.
    pub at_refresh: usize,
    pub to_first_line: Option<Spread>,
    // Among a refresh's lines: a frame that tears, or a time that's wrong.
    pub mid_refresh: usize,
    // Outside the refreshes that were read, or next to an edge that the
    // readings don't place well enough.
    pub unchecked: usize,
}

// Checks each screen time against the first line that follows it, and the start
// of the vertical blank before that line.
pub fn check_screen_times(presents: &[Present], events: &[Event], frequency: i64) -> ScanLineSummary {
    let first_lines: Vec<&Event> = events.iter().filter(|event| event.edge == Edge::FirstLine).collect();
    let blank_starts: Vec<&Event> = events.iter().filter(|event| event.edge == Edge::BlankStart).collect();
    let sharp = frequency / SHARP;
    let blurry = frequency / BLURRY;
    let margin = frequency / MARGIN;
    let milliseconds = |ticks: i64| ticks as f64 * 1000.0 / frequency as f64;
    let intervals: Vec<f64> = refresh_intervals(events, sharp).into_iter().map(milliseconds).collect();
    let mut summary = ScanLineSummary {
        refreshes: first_lines.len(),
        refresh_interval: median(&intervals),
        at_refresh: 0,
        to_first_line: None,
        mid_refresh: 0,
        unchecked: 0,
    };
    let mut to_first_line = Vec::new();
    for present in presents {
        let Some(screen) = present.screen else {
            continue;
        };
        // The scan line must have been read all the way around the screen time.
        let next = first_lines.partition_point(|event| event.time <= screen);
        let (Some(first_line), Some(previous)) = (first_lines.get(next), next.checked_sub(1).map(|index| first_lines[index]))
        else {
            summary.unchecked += 1;
            continue;
        };
        let blank = blank_starts.partition_point(|event| event.time <= first_line.time);
        let blank_start = match blank.checked_sub(1).map(|index| blank_starts[index]) {
            // The blank before this first line, not one before an earlier one.
            Some(blank_start) if blank_start.time >= previous.time => blank_start,
            _ => {
                summary.unchecked += 1;
                continue;
            }
        };
        if first_line.uncertainty > sharp || blank_start.uncertainty > blurry {
            summary.unchecked += 1;
            continue;
        }
        if screen >= blank_start.time - blank_start.uncertainty - margin {
            summary.at_refresh += 1;
            to_first_line.push(milliseconds(first_line.time - screen));
        } else {
            summary.mid_refresh += 1;
        }
    }
    summary.to_first_line = Spread::of(&to_first_line);
    summary
}

pub fn scan_line_report(summary: &ScanLineSummary) -> String {
    let none = || "none".to_string();
    let lines = [
        (
            "Refreshes",
            format!(
                "{}, {} apart (median)",
                summary.refreshes,
                summary.refresh_interval.map_or_else(none, |interval| format!("{interval:.2} ms"))
            ),
        ),
        (
            "At a refresh",
            match summary.to_first_line {
                Some(spread) => format!(
                    "{}, {:.2} ms before its first line (median), {:.2} to {:.2} ms (5th to 95th percentile)",
                    summary.at_refresh, spread.median, spread.low, spread.high
                ),
                None => summary.at_refresh.to_string(),
            },
        ),
        ("Mid-refresh", summary.mid_refresh.to_string()),
        ("Unchecked", summary.unchecked.to_string()),
    ];
    let mut text = String::new();
    for (label, value) in lines {
        let _ = writeln!(text, "  {label:<17}{value}");
    }
    text
}
