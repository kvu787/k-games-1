use frame_times::{ScanLineSummary, Spread, check_screen_times, scan_line_report};
use present_timing::{Present, PresentMode};
use scan_line::{Edge, Event};

const FREQUENCY: i64 = 10_000_000;
const MICROSECOND: i64 = FREQUENCY / 1_000_000;

// `screen` is in microseconds.
fn shown(screen: i64) -> Present {
    Present {
        start: (screen - 5000) * MICROSECOND,
        thread: 1,
        swap_chain: 0,
        mode: PresentMode::IndependentFlip,
        tearing: false,
        screen: Some(screen * MICROSECOND),
        flip_delay: 0,
    }
}

fn missed() -> Present {
    Present {
        screen: None,
        ..shown(0)
    }
}

fn event(edge: Edge, time: i64, uncertainty: i64) -> Event {
    Event {
        edge,
        time: time * MICROSECOND,
        uncertainty: uncertainty * MICROSECOND,
    }
}

// Refreshes with their first lines at these times, each after a vertical blank
// of `blank`, in microseconds.
fn refreshes(first_lines: &[i64], blank: i64) -> Vec<Event> {
    first_lines
        .iter()
        .flat_map(|&first_line| [event(Edge::BlankStart, first_line - blank, 1), event(Edge::FirstLine, first_line, 1)])
        .collect()
}

fn at_120_hz(count: usize) -> Vec<i64> {
    (0..count as i64).map(|index| 10_000 + index * 25_000 / 3).collect()
}

fn assert_close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-9, "{actual} isn't {expected}");
}

#[test]
fn screen_times_in_the_vertical_blank_are_at_refreshes() {
    let first_lines = at_120_hz(5);
    let events = refreshes(&first_lines, 467);
    let presents: Vec<Present> = first_lines[1..4].iter().map(|first_line| shown(first_line - 467)).collect();
    let summary = check_screen_times(&presents, &events, FREQUENCY);
    assert_eq!(summary.refreshes, 5);
    assert_close(summary.refresh_interval.unwrap(), 8.333);
    assert_eq!((summary.at_refresh, summary.mid_refresh, summary.unchecked), (3, 0, 0));
    let spread = summary.to_first_line.unwrap();
    assert_close(spread.median, 0.467);
    assert_close(spread.low, 0.467);
    assert_close(spread.high, 0.467);
}

#[test]
fn with_a_variable_refresh_rate_a_refresh_starts_as_its_long_blank_ends() {
    // 100 frames a second at 120 Hz: each refresh waits in the blank.
    let first_lines: Vec<i64> = (0..5).map(|index| 10_000 + index * 10_000).collect();
    let events = refreshes(&first_lines, 1_980);
    let presents: Vec<Present> = first_lines[1..].iter().map(|first_line| shown(first_line - 450)).collect();
    let summary = check_screen_times(&presents, &events, FREQUENCY);
    assert_close(summary.refresh_interval.unwrap(), 10.0);
    assert_eq!((summary.at_refresh, summary.mid_refresh, summary.unchecked), (4, 0, 0));
    assert_close(summary.to_first_line.unwrap().median, 0.45);
}

#[test]
fn screen_times_that_are_milliseconds_early_are_mid_refresh() {
    // As PresentMon times G-SYNC's flips at the display's highest rate.
    let first_lines = at_120_hz(5);
    let events = refreshes(&first_lines, 467);
    let presents: Vec<Present> = first_lines[1..].iter().map(|first_line| shown(first_line - 5_467)).collect();
    let summary = check_screen_times(&presents, &events, FREQUENCY);
    assert_eq!((summary.at_refresh, summary.mid_refresh, summary.unchecked), (0, 4, 0));
    assert_eq!(summary.to_first_line, None);
}

#[test]
fn a_screen_time_up_to_a_tenth_of_a_millisecond_before_the_blank_is_at_its_refresh() {
    let first_lines = at_120_hz(3);
    let events = refreshes(&first_lines, 467);
    let blank_start = first_lines[1] - 467;
    let summary = check_screen_times(&[shown(blank_start - 100)], &events, FREQUENCY);
    assert_eq!((summary.at_refresh, summary.mid_refresh), (1, 0));
    assert_close(summary.to_first_line.unwrap().median, 0.567);
    let summary = check_screen_times(&[shown(blank_start - 102)], &events, FREQUENCY);
    assert_eq!((summary.at_refresh, summary.mid_refresh), (0, 1));
    let summary = check_screen_times(&[shown(first_lines[1])], &events, FREQUENCY);
    assert_eq!((summary.at_refresh, summary.mid_refresh), (0, 1));
}

#[test]
fn a_blank_start_that_the_display_s_interrupt_blurs_is_at_its_earliest() {
    let first_lines = at_120_hz(3);
    let mut events = refreshes(&first_lines, 467);
    let blank_start = first_lines[1] - 467;
    events[2].uncertainty = 150 * MICROSECOND;
    let summary = check_screen_times(&[shown(blank_start - 250)], &events, FREQUENCY);
    assert_eq!((summary.at_refresh, summary.mid_refresh, summary.unchecked), (1, 0, 0));
    let summary = check_screen_times(&[shown(blank_start - 251)], &events, FREQUENCY);
    assert_eq!((summary.at_refresh, summary.mid_refresh, summary.unchecked), (0, 1, 0));
    events[2].uncertainty = 251 * MICROSECOND;
    let summary = check_screen_times(&[shown(blank_start)], &events, FREQUENCY);
    assert_eq!((summary.at_refresh, summary.mid_refresh, summary.unchecked), (0, 0, 1));
}

#[test]
fn screen_times_that_the_scan_line_doesnt_place_are_unchecked() {
    let first_lines = at_120_hz(4);
    let mut events = refreshes(&first_lines, 467);
    events[5].uncertainty = 60 * MICROSECOND;
    let presents = [
        shown(first_lines[0] - 300),
        shown(first_lines[1] - 467),
        shown(first_lines[2] - 467),
        shown(first_lines[3] - 467),
        shown(first_lines[3] + 100),
        missed(),
    ];
    let summary = check_screen_times(&presents, &events, FREQUENCY);
    assert_eq!((summary.at_refresh, summary.mid_refresh, summary.unchecked), (2, 0, 3));
    // Its intervals don't count either.
    assert_close(summary.refresh_interval.unwrap(), 8.333);
}

#[test]
fn spreads_are_the_median_and_the_5th_and_95th_percentiles() {
    let values: Vec<f64> = (1..=100).map(f64::from).collect();
    assert_eq!(
        Spread::of(&values),
        Some(Spread {
            median: 50.5,
            low: 5.0,
            high: 95.0
        })
    );
    assert_eq!(Spread::of(&[]), None);
}

#[test]
fn the_report_has_a_line_for_each_count() {
    let summary = ScanLineSummary {
        refreshes: 1161,
        refresh_interval: Some(8.62),
        at_refresh: 1150,
        to_first_line: Some(Spread {
            median: 0.47,
            low: 0.44,
            high: 0.48,
        }),
        mid_refresh: 1,
        unchecked: 3,
    };
    assert_eq!(
        scan_line_report(&summary),
        "  Refreshes        1161, 8.62 ms apart (median)\n\
         \x20 At a refresh     1150, 0.47 ms before its first line (median), 0.44 to 0.48 ms (5th to 95th percentile)\n\
         \x20 Mid-refresh      1\n\
         \x20 Unchecked        3\n"
    );
    let empty = ScanLineSummary {
        refreshes: 0,
        refresh_interval: None,
        at_refresh: 0,
        to_first_line: None,
        mid_refresh: 0,
        unchecked: 0,
    };
    assert!(scan_line_report(&empty).starts_with("  Refreshes        0, none apart (median)\n  At a refresh     0\n"));
}
