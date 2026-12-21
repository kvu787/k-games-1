// Tests what the window does with Windows' cursor, on made-up facts, as tests
// never take focus.

use gui_1::{ClipHolder, CursorAction, CursorFacts, CursorKeeper, CursorMode, clip_holder, on_screens};
use windows_bindings_raw::{POINT, RECT};

use CursorAction::{Confine, Hide, Place, PlacePointer, Release, Show};

// The window's client area on the screen, the whole of the screens, which is
// the confinement without one, and another program's window.
const AREA: RECT = RECT { left: 0, top: 0, right: 2560, bottom: 1440 };
const SCREENS: RECT = RECT { left: -2560, top: 0, right: 5120, bottom: 1440 };
const OTHER: RECT = RECT { left: 2560, top: 0, right: 5120, bottom: 1440 };

const AT_CURSOR: POINT = POINT { x: 300, y: 400 };

fn facts(focused: bool, clip: RECT) -> CursorFacts {
    CursorFacts {
        focused,
        area: Some(AREA),
        button_held: false,
        clicked: false,
        cursor: AT_CURSOR,
        clip,
        screens: SCREENS,
    }
}

fn keeping() -> CursorKeeper {
    let mut keeper = CursorKeeper::new(true);
    keeper.set_pointer(POINT { x: 100, y: 200 });
    assert_eq!(keeper.update(facts(true, SCREENS)), [Confine(AREA), Hide, PlacePointer(AT_CURSOR)]);
    keeper
}

const AT_POINTER: POINT = POINT { x: 100, y: 200 };

#[test]
fn alt_tab_out_and_back() {
    let mut keeper = keeping();
    assert!(keeper.keeps());
    assert_eq!(keeper.update(facts(true, AREA)), []);
    assert_eq!(keeper.update(facts(false, AREA)), [Release, Show, Place(AT_POINTER)]);
    assert!(!keeper.keeps());
    assert_eq!(keeper.update(facts(false, SCREENS)), []);
    assert_eq!(keeper.update(facts(true, SCREENS)), [Confine(AREA), Hide, PlacePointer(AT_CURSOR)]);
}

// Windows releases the confinement itself when it activates a normal window.
#[test]
fn a_confinement_that_windows_released_is_not_released_again() {
    let mut keeper = keeping();
    assert_eq!(keeper.update(facts(false, SCREENS)), [Show, Place(AT_POINTER)]);
}

// The Start menu takes the foreground without Windows releasing the
// confinement.
#[test]
fn the_start_menu_lets_the_cursor_go() {
    let mut keeper = keeping();
    assert_eq!(keeper.update(facts(false, AREA)), [Release, Show, Place(AT_POINTER)]);
}

// The program that got focus may confine the cursor before the window finds
// that it lost focus.
#[test]
fn another_program_s_confinement_is_left_alone() {
    let mut keeper = keeping();
    assert_eq!(keeper.update(facts(false, OTHER)), [Show]);
    assert!(!keeper.keeps());
}

// The secure desktop, or a program in the background, can change it.
#[test]
fn a_changed_confinement_is_confined_again() {
    let mut keeper = keeping();
    assert_eq!(keeper.update(facts(true, SCREENS)), [Confine(AREA)]);
    assert_eq!(keeper.update(facts(true, OTHER)), [Confine(AREA)]);
    assert_eq!(keeper.update(facts(true, AREA)), []);
}

#[test]
fn minimizing_lets_the_cursor_go_without_placing_it() {
    let mut keeper = keeping();
    let minimized = CursorFacts { area: None, ..facts(false, AREA) };
    assert_eq!(keeper.update(minimized), [Release, Show]);
}

// Windows doesn't release a confinement when its program ends.
#[test]
fn closing_lets_the_cursor_go() {
    let mut keeper = keeping();
    assert_eq!(keeper.let_go(facts(false, AREA)), [Release, Show, Place(AT_POINTER)]);
    assert_eq!(keeper.let_go(facts(false, AREA)), []);
}

// The button is held from a click elsewhere, like a drag in another program.
#[test]
fn a_held_button_puts_off_keeping_the_cursor_but_doesn_t_let_it_go() {
    let mut keeper = CursorKeeper::new(true);
    let held = |clip| CursorFacts { button_held: true, ..facts(true, clip) };
    assert_eq!(keeper.update(held(SCREENS)), []);
    assert!(!keeper.keeps());
    assert_eq!(keeper.update(held(SCREENS)), []);
    assert_eq!(keeper.update(facts(true, SCREENS)), [Confine(AREA), Hide, PlacePointer(AT_CURSOR)]);
    assert_eq!(keeper.update(held(AREA)), []);
    assert!(keeper.keeps());
}

#[test]
fn a_click_on_the_window_keeps_the_cursor_as_it_goes_down() {
    let mut keeper = CursorKeeper::new(true);
    let click = CursorFacts { button_held: true, clicked: true, ..facts(true, SCREENS) };
    assert_eq!(keeper.update(click), [Confine(AREA), Hide, PlacePointer(AT_CURSOR)]);
    assert!(keeper.keeps());
    let held = CursorFacts { button_held: true, ..facts(true, AREA) };
    assert_eq!(keeper.update(held), []);
    assert_eq!(keeper.update(facts(true, AREA)), []);
    assert!(keeper.keeps());
}

#[test]
fn the_pointer_is_placed_where_the_cursor_is_as_the_window_starts_to_keep_it() {
    let shifted = RECT { left: 100, top: 50, right: 2660, bottom: 1490 };
    let at = |x, y| CursorFacts { area: Some(shifted), cursor: POINT { x, y }, ..facts(true, SCREENS) };
    let kept = on_screens(shifted, SCREENS).unwrap();
    let away = CursorFacts { focused: false, clip: kept, ..at(0, 0) };
    let mut keeper = CursorKeeper::new(true);
    assert_eq!(keeper.update(at(700, 650)), [Confine(kept), Hide, PlacePointer(POINT { x: 600, y: 600 })]);
    assert_eq!(keeper.update(CursorFacts { clip: kept, ..at(900, 900) }), []);
    for ((x, y), placed) in [((100, 50), POINT { x: 0, y: 0 }), ((2659, 1439), POINT { x: 2559, y: 1389 })] {
        keeper.update(away);
        assert_eq!(keeper.update(at(x, y)), [Confine(kept), Hide, PlacePointer(placed)]);
    }
}

#[test]
fn the_pointer_is_placed_in_the_middle_if_the_cursor_is_outside() {
    let shifted = RECT { left: 100, top: 50, right: 2660, bottom: 1490 };
    let at = |x, y| CursorFacts { area: Some(shifted), cursor: POINT { x, y }, ..facts(true, SCREENS) };
    let kept = on_screens(shifted, SCREENS).unwrap();
    let away = CursorFacts { focused: false, clip: kept, ..at(0, 0) };
    let middle = POINT { x: 1280, y: 720 };
    let mut keeper = CursorKeeper::new(true);
    for (x, y) in [(-1000, 20), (4000, 700), (2660, 700), (99, 700), (700, 49), (700, 1440)] {
        assert_eq!(keeper.update(at(x, y)), [Confine(kept), Hide, PlacePointer(middle)], "from ({x}, {y})");
        keeper.update(away);
    }
    let past = RECT { left: 4000, top: 0, right: 6560, bottom: 1440 };
    let part = on_screens(past, SCREENS).unwrap();
    let off = CursorFacts { area: Some(past), cursor: POINT { x: 0, y: 0 }, ..facts(true, SCREENS) };
    assert_eq!(keeper.update(off), [Confine(part), Hide, PlacePointer(POINT { x: 1119, y: 720 })]);
}

// Focus that comes later, with a button held elsewhere, waits for the button.
#[test]
fn a_click_counts_only_on_the_check_that_hears_of_it() {
    let mut keeper = CursorKeeper::new(true);
    let click = CursorFacts { button_held: false, clicked: true, ..facts(false, SCREENS) };
    assert_eq!(keeper.update(click), []);
    assert!(!keeper.keeps());
    let held = CursorFacts { button_held: true, ..facts(true, SCREENS) };
    assert_eq!(keeper.update(held), []);
    assert!(!keeper.keeps());
}

#[test]
fn the_cursor_is_placed_inside_the_area() {
    let mut keeper = CursorKeeper::new(true);
    keeper.update(facts(true, SCREENS));
    assert_eq!(keeper.update(facts(false, AREA)), [Release, Show, Place(POINT { x: 1280, y: 720 })]);
    keeper.update(facts(true, SCREENS));
    keeper.set_pointer(POINT { x: 5000, y: -3 });
    assert_eq!(keeper.update(facts(false, AREA)), [Release, Show, Place(POINT { x: 2559, y: 0 })]);
}

#[test]
fn whose_confinement_it_is() {
    assert_eq!(clip_holder(AREA, AREA, SCREENS), ClipHolder::Window);
    assert_eq!(clip_holder(SCREENS, AREA, SCREENS), ClipHolder::Nobody);
    assert_eq!(clip_holder(OTHER, AREA, SCREENS), ClipHolder::Other);
}

// Windows keeps a confinement within the screens.
#[test]
fn a_client_area_past_the_screens_edge_keeps_its_part_on_them() {
    let area = RECT { left: 4000, top: 0, right: 6560, bottom: 1440 };
    let part = RECT { left: 4000, top: 0, right: 5120, bottom: 1440 };
    assert_eq!(on_screens(area, SCREENS), Some(part));
    let past = |focused, clip| CursorFacts { area: Some(area), ..facts(focused, clip) };
    let mut keeper = CursorKeeper::new(true);
    keeper.set_pointer(POINT { x: 2000, y: 700 });
    assert_eq!(keeper.update(past(true, SCREENS)), [Confine(part), Hide, PlacePointer(POINT { x: 1119, y: 720 })]);
    assert_eq!(keeper.update(past(true, part)), []);
    assert_eq!(keeper.update(past(false, part)), [Release, Show, Place(POINT { x: 5119, y: 700 })]);
}

// Windows doesn't release what a program that ended left behind.
#[test]
fn a_confinement_left_from_before_is_not_nobody_s() {
    let mut keeper = CursorKeeper::new(true);
    keeper.set_pointer(AT_POINTER);
    assert_eq!(keeper.update(facts(true, OTHER)), [Confine(AREA), Hide, PlacePointer(AT_CURSOR)]);
    assert_eq!(keeper.update(facts(false, SCREENS)), [Show, Place(AT_POINTER)]);
}

// A display was connected meanwhile.
#[test]
fn a_release_is_to_the_screens_as_they_are() {
    let mut keeper = keeping();
    let wider = RECT { right: 7680, ..SCREENS };
    let after = CursorFacts { screens: wider, ..facts(false, wider) };
    assert_eq!(keeper.update(after), [Show, Place(AT_POINTER)]);
}

// A confinement to it would pin the cursor to a point, hidden.
#[test]
fn an_empty_client_area_keeps_nothing() {
    let mut keeper = CursorKeeper::new(true);
    let empty = CursorFacts { area: Some(RECT { left: 100, top: 100, right: 100, bottom: 100 }), ..facts(true, SCREENS) };
    assert_eq!(keeper.update(empty), []);
    assert!(!keeper.keeps());
    let off = CursorFacts { area: Some(RECT { left: 6000, top: 0, right: 8560, bottom: 1440 }), ..facts(true, SCREENS) };
    assert_eq!(keeper.update(off), []);
    assert!(!keeper.keeps());
}

#[test]
fn a_client_area_that_leaves_the_screens_lets_the_cursor_go_with_focus() {
    let mut keeper = keeping();
    let off = CursorFacts { area: Some(RECT { left: 6000, top: 0, right: 8560, bottom: 1440 }), ..facts(true, AREA) };
    assert_eq!(keeper.update(off), [Release, Show]);
    assert!(!keeper.keeps());
    assert_eq!(keeper.update(facts(true, SCREENS)), [Confine(AREA), Hide, PlacePointer(AT_CURSOR)]);
    assert!(keeper.keeps());
}

#[test]
fn without_mice_the_cursor_is_left_alone() {
    let mut keeper = CursorKeeper::new(false);
    assert_eq!(keeper.update(facts(true, SCREENS)), []);
    assert!(!keeper.keeps());
    assert_eq!(keeper.update(facts(false, SCREENS)), []);
    assert_eq!(keeper.let_go(facts(false, SCREENS)), []);
}

#[test]
fn switching_while_the_window_keeps_the_cursor_shows_it_where_the_pointer_is_or_hides_it() {
    let mut keeper = keeping();
    assert_eq!(keeper.set_mode(CursorMode::Windows, facts(true, AREA)), [Show, Place(AT_POINTER)]);
    assert_eq!(keeper.mode(), CursorMode::Windows);
    assert!(keeper.keeps());
    assert_eq!(keeper.set_mode(CursorMode::Windows, facts(true, AREA)), []);
    assert_eq!(keeper.update(facts(true, AREA)), []);
    assert_eq!(keeper.set_mode(CursorMode::GameInput, facts(true, AREA)), [Hide]);
    assert_eq!(keeper.mode(), CursorMode::GameInput);
    assert!(keeper.keeps());
}

#[test]
fn switching_to_windows_mode_places_the_cursor_inside_the_area() {
    let mut keeper = CursorKeeper::new(true);
    keeper.update(facts(true, SCREENS));
    assert_eq!(keeper.set_mode(CursorMode::Windows, facts(true, AREA)), [Show, Place(POINT { x: 1280, y: 720 })]);
    keeper.set_mode(CursorMode::GameInput, facts(true, AREA));
    keeper.set_pointer(POINT { x: 5000, y: -3 });
    assert_eq!(keeper.set_mode(CursorMode::Windows, facts(true, AREA)), [Show, Place(POINT { x: 2559, y: 0 })]);
    let shifted = RECT { left: 100, top: 50, right: 2660, bottom: 1490 };
    let mut keeper = CursorKeeper::new(true);
    let at = CursorFacts { area: Some(shifted), ..facts(true, SCREENS) };
    keeper.update(at);
    keeper.set_pointer(POINT { x: 10, y: 20 });
    assert_eq!(keeper.set_mode(CursorMode::Windows, at), [Show, Place(POINT { x: 110, y: 70 })]);
}

#[test]
fn windows_mode_keeps_the_cursor_shown_and_lets_it_go_where_it_is() {
    let mut keeper = CursorKeeper::new(true);
    keeper.set_pointer(AT_POINTER);
    assert_eq!(keeper.set_mode(CursorMode::Windows, facts(true, SCREENS)), []);
    assert_eq!(keeper.update(facts(true, SCREENS)), [Confine(AREA), PlacePointer(AT_CURSOR)]);
    assert!(keeper.keeps());
    assert_eq!(keeper.update(facts(true, AREA)), []);
    assert_eq!(keeper.update(facts(true, OTHER)), [Confine(AREA)]);
    assert_eq!(keeper.update(facts(false, AREA)), [Release]);
    assert!(!keeper.keeps());
    assert_eq!(keeper.update(facts(true, SCREENS)), [Confine(AREA), PlacePointer(AT_CURSOR)]);
    assert_eq!(keeper.update(facts(false, SCREENS)), []);
    keeper.update(facts(true, SCREENS));
    assert_eq!(keeper.update(facts(false, OTHER)), []);
    keeper.update(facts(true, SCREENS));
    let minimized = CursorFacts { area: None, ..facts(false, AREA) };
    assert_eq!(keeper.update(minimized), [Release]);
    keeper.update(facts(true, SCREENS));
    assert_eq!(keeper.let_go(facts(false, AREA)), [Release]);
}

#[test]
fn in_windows_mode_a_cursor_outside_is_put_in_the_middle() {
    let shifted = RECT { left: 100, top: 50, right: 2660, bottom: 1490 };
    let at = |x, y| CursorFacts { area: Some(shifted), cursor: POINT { x, y }, ..facts(true, SCREENS) };
    let kept = on_screens(shifted, SCREENS).unwrap();
    let away = CursorFacts { focused: false, clip: kept, ..at(0, 0) };
    let mut keeper = CursorKeeper::new(true);
    keeper.set_mode(CursorMode::Windows, at(0, 0));
    for (x, y) in [(-1000, 20), (4000, 700), (99, 700), (700, 1440)] {
        let middle = POINT { x: 1380, y: 770 };
        assert_eq!(keeper.update(at(x, y)), [Confine(kept), Place(middle), PlacePointer(POINT { x: 1280, y: 720 })], "from ({x}, {y})");
        keeper.update(away);
    }
    assert_eq!(keeper.update(at(700, 650)), [Confine(kept), PlacePointer(POINT { x: 600, y: 600 })]);
}

#[test]
fn switching_without_keeping_the_cursor_changes_only_how_it_s_kept_next() {
    let mut keeper = CursorKeeper::new(true);
    let held = CursorFacts { button_held: true, ..facts(true, SCREENS) };
    assert_eq!(keeper.update(held), []);
    assert_eq!(keeper.set_mode(CursorMode::Windows, held), []);
    assert_eq!(keeper.update(facts(true, SCREENS)), [Confine(AREA), PlacePointer(AT_CURSOR)]);
    assert_eq!(keeper.update(facts(false, AREA)), [Release]);
    assert_eq!(keeper.set_mode(CursorMode::GameInput, facts(false, SCREENS)), []);
    assert_eq!(keeper.update(facts(true, SCREENS)), [Confine(AREA), Hide, PlacePointer(AT_CURSOR)]);

    let mut keeper = CursorKeeper::new(false);
    assert_eq!(keeper.set_mode(CursorMode::Windows, facts(true, SCREENS)), []);
    assert_eq!(keeper.update(facts(true, SCREENS)), []);
    assert!(!keeper.keeps());
    assert_eq!(keeper.mode(), CursorMode::Windows);
}

#[test]
fn the_pointer_follows_the_cursor_s_moves_in_windows_mode() {
    let shifted = RECT { left: 100, top: 50, right: 2660, bottom: 1490 };
    let at = |x, y| CursorFacts { area: Some(shifted), cursor: POINT { x, y }, ..facts(true, SCREENS) };
    let mut keeper = CursorKeeper::new(true);
    keeper.set_mode(CursorMode::Windows, at(0, 0));
    assert!(!keeper.follows());
    assert_eq!(keeper.follow(POINT { x: 500, y: 500 }, shifted), None);
    keeper.update(at(700, 650));
    assert!(keeper.follows());
    assert_eq!(keeper.follow(POINT { x: 700, y: 650 }, shifted), None);
    assert_eq!(keeper.follow(POINT { x: 710, y: 655 }, shifted), Some(POINT { x: 610, y: 605 }));
    assert_eq!(keeper.follow(POINT { x: 710, y: 655 }, shifted), None);
    assert_eq!(keeper.follow(POINT { x: 700, y: 650 }, shifted), Some(POINT { x: 600, y: 600 }));
}

#[test]
fn where_the_window_put_the_cursor_is_no_move_of_it() {
    let mut keeper = CursorKeeper::new(true);
    keeper.set_mode(CursorMode::Windows, facts(true, SCREENS));
    let outside = CursorFacts { cursor: POINT { x: 4000, y: 700 }, ..facts(true, SCREENS) };
    assert_eq!(keeper.update(outside), [Confine(AREA), Place(POINT { x: 1280, y: 720 }), PlacePointer(POINT { x: 1280, y: 720 })]);
    assert_eq!(keeper.follow(POINT { x: 1280, y: 720 }, AREA), None);
    assert_eq!(keeper.follow(POINT { x: 1281, y: 720 }, AREA), Some(POINT { x: 1281, y: 720 }));

    let mut keeper = keeping();
    assert_eq!(keeper.set_mode(CursorMode::Windows, facts(true, AREA)), [Show, Place(AT_POINTER)]);
    assert_eq!(keeper.follow(AT_POINTER, AREA), None);
    assert_eq!(keeper.follow(AT_CURSOR, AREA), Some(AT_CURSOR));
}

#[test]
fn the_pointer_follows_only_while_the_window_keeps_the_cursor_in_windows_mode() {
    let mut keeper = keeping();
    assert!(!keeper.follows());
    assert_eq!(keeper.follow(POINT { x: 5, y: 5 }, AREA), None);
    keeper.set_mode(CursorMode::Windows, facts(true, AREA));
    assert_eq!(keeper.follow(POINT { x: 5, y: 5 }, AREA), Some(POINT { x: 5, y: 5 }));
    keeper.update(facts(false, AREA));
    assert!(!keeper.follows());
    assert_eq!(keeper.follow(POINT { x: 6, y: 6 }, AREA), None);
    keeper.update(facts(true, SCREENS));
    assert!(keeper.follows());
    assert_eq!(keeper.follow(AT_CURSOR, AREA), None);
    keeper.set_mode(CursorMode::GameInput, facts(true, AREA));
    assert_eq!(keeper.follow(POINT { x: 7, y: 7 }, AREA), None);
    keeper.set_pointer(POINT { x: 7, y: 7 });
    assert_eq!(keeper.set_mode(CursorMode::Windows, facts(true, AREA)), [Show, Place(POINT { x: 7, y: 7 })]);
    assert_eq!(keeper.follow(POINT { x: 7, y: 7 }, AREA), None);
}
