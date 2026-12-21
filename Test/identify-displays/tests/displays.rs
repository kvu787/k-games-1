// Only a display that isn't at 100% scale can tell a thread's DPI awareness.

use windows_bindings_raw::{DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext};

const UNAWARE: isize = -1;

fn seen_with(context: isize) -> Vec<(String, [i32; 4], [i32; 4], u32)> {
    std::thread::spawn(move || {
        unsafe { SetThreadDpiAwarenessContext(context as DPI_AWARENESS_CONTEXT) };
        displays::enumerate()
            .unwrap()
            .into_iter()
            .map(|display| {
                let rect = |r: windows_bindings_raw::RECT| [r.left, r.top, r.right, r.bottom];
                (display.identifier, rect(display.area), rect(display.work_area), display.dpi)
            })
            .collect()
    })
    .join()
    .unwrap()
}

#[test]
fn a_thread_that_isnt_dpi_aware_sees_the_displays_as_they_are() {
    let aware = seen_with(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2 as isize);
    assert!(!aware.is_empty());
    assert_eq!(seen_with(UNAWARE), aware);
}
