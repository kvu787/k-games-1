// Reads a display's real scan line for a quarter of a second, which keeps a
// core busy that long.

use scan_line::{Edge, Sampler, ScanLine, frequency, refresh_intervals};

#[test]
fn a_display_refreshes_and_its_edges_are_sharp() {
    let displays = displays::enumerate().unwrap();
    let display = displays.first().expect("a display");
    let scan_line = ScanLine::open(display.monitor).unwrap();
    scan_line.read().unwrap();
    drop(scan_line);

    let sampler = Sampler::start(display.monitor).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(250));
    let recording = sampler.stop();

    let frequency = frequency();
    assert_eq!(recording.errors, 0);
    // A read, and the wait before it, take about 30 microseconds: one every
    // 50 at most.
    assert!(recording.readings > 5_000, "{} readings", recording.readings);
    assert!(recording.end - recording.start >= frequency / 4);
    let first_lines = recording.events.iter().filter(|event| event.edge == Edge::FirstLine).count();
    let blank_starts = recording.events.iter().filter(|event| event.edge == Edge::BlankStart).count();
    // At 24 Hz or faster, without the refresh rate of a display that's
    // asleep, and at 500 Hz or slower.
    assert!((6..=126).contains(&first_lines), "{first_lines} first lines");
    assert!(first_lines.abs_diff(blank_starts) <= 1);
    // Nearly all first lines to within 50 microseconds. The display's
    // interrupt at a blank's start often holds up the reading that would see
    // it by 0.1 ms.
    let sharp = recording
        .events
        .iter()
        .filter(|event| event.edge == Edge::FirstLine && event.uncertainty <= frequency / 20_000)
        .count();
    assert!(sharp * 10 >= first_lines * 9, "{sharp} of {first_lines} first lines sharp");
    let blurry = recording.events.iter().filter(|event| event.uncertainty > frequency / 4_000).count();
    assert!(blurry * 10 <= recording.events.len(), "{blurry} of {} edges blurry", recording.events.len());
    for interval in refresh_intervals(&recording.events, frequency / 20_000) {
        let milliseconds = interval as f64 * 1000.0 / frequency as f64;
        assert!((2.0..=42.0).contains(&milliseconds), "{milliseconds} ms between refreshes");
    }
}

// A sampler that's dropped stops its thread, and waits for it, at once.
#[test]
fn a_dropped_sampler_stops() {
    let displays = displays::enumerate().unwrap();
    let display = displays.first().expect("a display");
    for _ in 0..3 {
        let sampler = Sampler::start(display.monitor).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        let before = std::time::Instant::now();
        drop(sampler);
        assert!(before.elapsed().as_millis() < 100, "took {:?} to stop", before.elapsed());
    }
}
