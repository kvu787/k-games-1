use scan_line::{Edge, Edges, Event, Position, Reading, refresh_intervals};

fn reading(time: i64, line: u32, vertical_blank: bool) -> Reading {
    Reading {
        start: time,
        end: time,
        position: Position { line, vertical_blank },
    }
}

fn event(edge: Edge, time: i64, uncertainty: i64) -> Event {
    Event { edge, time, uncertainty }
}

#[test]
fn the_first_reading_has_no_edge() {
    let mut edges = Edges::new();
    assert_eq!(edges.push(reading(100, 1439, false)), vec![]);
}

#[test]
fn the_blank_starts_and_the_first_line_comes_halfway_between_two_readings() {
    let mut edges = Edges::new();
    edges.push(reading(100, 1438, false));
    assert_eq!(edges.push(reading(110, 1439, false)), vec![]);
    assert_eq!(edges.push(reading(120, 1441, true)), vec![event(Edge::BlankStart, 115, 5)]);
    assert_eq!(edges.push(reading(130, 1460, true)), vec![]);
    assert_eq!(edges.push(reading(141, 0, false)), vec![event(Edge::FirstLine, 135, 6)]);
    assert_eq!(edges.push(reading(150, 3, false)), vec![]);
}

#[test]
fn lines_that_wrap_without_a_reading_in_the_blank_have_both_edges() {
    let mut edges = Edges::new();
    edges.push(reading(100, 1400, false));
    assert_eq!(
        edges.push(reading(200, 20, false)),
        vec![event(Edge::BlankStart, 150, 50), event(Edge::FirstLine, 150, 50)]
    );
}

#[test]
fn an_edge_is_anywhere_from_the_first_reading_s_start_to_the_second_s_end() {
    let mut edges = Edges::new();
    let slow = |start, end, line, vertical_blank| Reading {
        start,
        end,
        position: Position { line, vertical_blank },
    };
    edges.push(slow(100, 104, 1439, false));
    // Windows held up this read, which could have been as early as at 106.
    assert_eq!(edges.push(slow(106, 400, 1442, true)), vec![event(Edge::BlankStart, 250, 150)]);
    assert_eq!(edges.push(slow(402, 405, 0, false)), vec![event(Edge::FirstLine, 255, 150)]);
}

#[test]
fn a_long_blank_of_a_variable_refresh_rate_is_one_blank() {
    let mut edges = Edges::new();
    edges.push(reading(0, 1439, false));
    assert_eq!(edges.push(reading(2, 1440, true)), vec![event(Edge::BlankStart, 1, 1)]);
    for time in (4..20_000).step_by(2) {
        assert_eq!(edges.push(reading(time, 1440, true)), vec![]);
    }
    assert_eq!(edges.push(reading(20_000, 0, false)), vec![event(Edge::FirstLine, 19_999, 1)]);
}

#[test]
fn refresh_intervals_are_between_first_lines_known_well_enough() {
    let events = [
        event(Edge::FirstLine, 0, 1),
        event(Edge::BlankStart, 79_000, 1),
        event(Edge::FirstLine, 83_333, 1),
        event(Edge::BlankStart, 162_000, 1),
        event(Edge::FirstLine, 166_666, 1),
        // Too uncertain, so neither interval beside it counts.
        event(Edge::FirstLine, 270_000, 500),
        event(Edge::FirstLine, 370_000, 2),
        event(Edge::FirstLine, 470_000, 2),
    ];
    assert_eq!(refresh_intervals(&events, 100), vec![83_333, 83_333, 100_000]);
    assert_eq!(refresh_intervals(&events[..1], 100), Vec::<i64>::new());
}
