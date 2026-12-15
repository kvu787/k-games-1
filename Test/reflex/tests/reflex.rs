// NVIDIA Reflex through NVAPI: the frame rate limit that a cap gives, and, on
// the NVIDIA GPU that KGames needs, that the driver takes the sleep mode, the
// sleep and the markers, as nvapi64.dll's functions and nvapi.h's structures
// say, for a device without a window. Test/gui-2's reflex.rs has Reflex hold
// a swap chain's frames.

use graphics::{AdapterChoice, Gpu};
use reflex::{Marker, Reflex, SleepMode, minimum_interval_us};

#[test]
fn the_minimum_interval_is_never_faster_than_the_rate() {
    assert_eq!(minimum_interval_us(115.0), 8696);
    assert_eq!(minimum_interval_us(116.0), 8621);
    assert_eq!(minimum_interval_us(100.0), 10_000);
    for rate in [59.0, 115.0, 116.0, 138.0, 224.0] {
        assert!(1_000_000.0 / minimum_interval_us(rate) as f64 <= rate, "{rate}");
    }
}

#[test]
fn rates_that_aren_t_above_0_have_no_limit() {
    for rate in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(minimum_interval_us(rate), 0, "{rate}");
    }
}

#[test]
fn a_cap_keeps_the_latency_low_without_boost() {
    let mode = SleepMode::capped(115.0);
    assert_eq!(
        mode,
        SleepMode {
            low_latency: true,
            boost: false,
            minimum_interval_us: 8696,
            use_markers_to_optimize: false,
        }
    );
    assert_eq!(SleepMode::default(), SleepMode::OFF);
}

// The fastest GPU, which on the computers that KGames supports is NVIDIA's.
fn nvidia() -> Gpu {
    let gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    assert!(gpu.name.contains("NVIDIA"), "KGames needs an NVIDIA GPU, and the fastest here is {}", gpu.name);
    gpu
}

// The driver takes each of the functions. A device that presents no frames
// has none to hold, so its sleeps return at once, and on 2026-12-15, the
// driver never said that it kept its latency low: Test/gui-2's reflex.rs
// checks that with a swap chain's frames.
#[test]
fn the_driver_takes_the_sleep_mode_the_sleep_and_the_markers() {
    let gpu = nvidia();
    let reflex = Reflex::new(&gpu.device).unwrap();
    assert!(!reflex.low_latency().unwrap());
    reflex.set_sleep_mode(SleepMode::capped(115.0)).unwrap();
    for frame in 1..=3 {
        reflex.sleep().unwrap();
        for marker in [Marker::SimulationStart, Marker::SimulationEnd, Marker::RenderSubmitStart, Marker::RenderSubmitEnd, Marker::PresentStart, Marker::PresentEnd] {
            reflex.mark(frame, marker).unwrap();
        }
    }
    reflex.set_sleep_mode(SleepMode::OFF).unwrap();
    assert!(!reflex.low_latency().unwrap());
}

// A device that isn't NVIDIA's has no Reflex, and says why.
#[test]
fn warp_has_no_reflex() {
    let gpu = Gpu::new(AdapterChoice::Warp).unwrap();
    let error = Reflex::new(&gpu.device).err().expect("WARP has Reflex");
    assert!(error.starts_with("NvAPI_D3D_GetSleepStatus failed"), "{error}");
}
