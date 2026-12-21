// NVIDIA Streamline, hooked by hand: the frame limit that a cap gives, the
// layouts of Streamline's structures, and, on the NVIDIA GPU that KGames
// needs, that sl.interposer.dll has NVIDIA's signature, that a session
// starts, finds Reflex and PCL, and upgrades a factory and a device to
// proxies, and that the driver takes Reflex's options, sleep and markers,
// for a device without a window. Test/graphics has a swap chain present
// through the proxies, and Test/gui-2's reflex.rs has Reflex hold its frames.

use graphics::{AdapterChoice, Gpu};
use streamline::{Marker, Options, Session, State, frame_limit_us, sl};
use windows_bindings_raw::*;
use windows_core::Interface;

#[test]
fn the_frame_limit_is_never_faster_than_the_rate() {
    assert_eq!(frame_limit_us(115.0), 8696);
    assert_eq!(frame_limit_us(116.0), 8621);
    assert_eq!(frame_limit_us(100.0), 10_000);
    for rate in [59.0, 115.0, 116.0, 138.0, 224.0] {
        assert!(1_000_000.0 / frame_limit_us(rate) as f64 <= rate, "{rate}");
    }
}

#[test]
fn rates_that_aren_t_above_0_have_no_limit() {
    for rate in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(frame_limit_us(rate), 0, "{rate}");
    }
}

#[test]
fn a_cap_keeps_the_latency_low_with_boost_or_without() {
    for boost in [true, false] {
        assert_eq!(
            Options::capped(115.0, boost),
            Options {
                low_latency: true,
                boost,
                frame_limit_us: 8696,
                use_markers_to_optimize: false,
            }
        );
    }
    assert_eq!(Options::default(), Options::OFF);
}

#[test]
fn statuses_have_streamline_s_names() {
    assert_eq!(sl::status_name(0), "eOk (0)");
    assert_eq!(sl::status_name(8), "eErrorNoPlugins (8)");
    assert_eq!(sl::status_name(39), "eWarnOutOfVRAM (39)");
    assert_eq!(sl::status_name(40), "status 40");
    assert_eq!(sl::status_name(-1), "status -1");
}

#[test]
fn the_sdk_version_is_2_14_16() {
    assert_eq!(sl::SDK_VERSION >> 16, (2 << 32) | (14 << 16) | 16);
    assert_eq!(sl::SDK_VERSION & 0xffff, 0xfedc);
}

// The fastest GPU, which on the computers that KGames supports is NVIDIA's.
fn nvidia() -> Gpu {
    let gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    assert!(gpu.name.contains("NVIDIA"), "KGames needs an NVIDIA GPU, and the fastest here is {}", gpu.name);
    gpu
}

fn luid(gpu: &Gpu) -> LUID {
    let mut description = DXGI_ADAPTER_DESC1::default();
    unsafe { gpu.adapter.GetDesc1(&mut description).ok().unwrap() };
    description.AdapterLuid
}

#[test]
fn every_dll_has_nvidia_s_signature() {
    // The session checks sl.interposer.dll's, and sl.interposer.dll checks
    // its plugins' as it loads them.
    let session = Session::start().unwrap();
    for feature in [sl::FEATURE_REFLEX, sl::FEATURE_PCL] {
        let version = session.feature_version(feature).unwrap();
        assert_eq!((version.major, version.minor, version.build), (2, 14, 16), "{feature}");
    }
}

#[test]
fn a_session_finds_reflex_and_upgrades_the_factory_and_the_device() {
    // Before the session, as Gpu::with_streamline makes them, the factory
    // and the device are the program's own.
    let gpu = nvidia();
    let mut session = Session::start().unwrap();
    session.supports(sl::FEATURE_REFLEX, luid(&gpu)).unwrap();
    session.supports(sl::FEATURE_PCL, luid(&gpu)).unwrap();
    assert!(session.reflex().is_none());
    session.set_d3d12_device(&gpu.device, true).unwrap();
    let reflex = session.reflex().unwrap();
    assert!(reflex.state().unwrap().low_latency_available);

    let factory = session.upgrade(&gpu.factory).unwrap();
    assert_ne!(factory.as_raw(), gpu.factory.as_raw());
    assert_eq!(session.native(&factory).unwrap().as_raw(), gpu.factory.as_raw());
    let device = session.upgrade(&gpu.device).unwrap();
    assert_ne!(device.as_raw(), gpu.device.as_raw());
    assert_eq!(session.native(&device).unwrap().as_raw(), gpu.device.as_raw());

    // A proxy device's command queues are proxies too.
    let queue: ID3D12CommandQueue = unsafe {
        device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
            Type: D3D12_COMMAND_LIST_TYPE_DIRECT,
            ..Default::default()
        })
    }
    .unwrap();
    let native_queue = session.native(&queue).unwrap();
    assert_ne!(queue.as_raw(), native_queue.as_raw());
}

// A device that presents no frames has none to hold, so its sleeps return at
// once.
#[test]
fn the_driver_takes_the_options_the_sleep_and_the_markers() {
    let gpu = nvidia();
    let mut session = Session::start().unwrap();
    session.set_d3d12_device(&gpu.device, true).unwrap();
    let reflex = session.reflex().unwrap();
    reflex.set_options(Options::capped(115.0, true)).unwrap();
    for index in 1..=3 {
        let frame = reflex.frame(index).unwrap();
        assert_eq!(frame.index, index);
        reflex.sleep(frame).unwrap();
        for marker in [Marker::SimulationStart, Marker::SimulationEnd, Marker::RenderSubmitStart, Marker::RenderSubmitEnd, Marker::PresentStart, Marker::PresentEnd] {
            reflex.mark(frame, marker).unwrap();
        }
    }
    reflex.set_options(Options::OFF).unwrap();
    assert_ne!(reflex.ping_message().unwrap(), 0);
}

// Sessions come one at a time, and one starts again after another shuts down.
#[test]
fn sessions_follow_one_another() {
    for _ in 0..3 {
        let gpu = nvidia();
        let mut session = Session::start().unwrap();
        session.set_d3d12_device(&gpu.device, true).unwrap();
        assert!(session.reflex().unwrap().state().unwrap().low_latency_available);
    }
}

// WARP isn't NVIDIA's: Streamline has Reflex for it, to collect latency
// stats, but no low latency mode, and the sleep, which then has nothing to
// do, and the markers still work, as NVIDIA asks programs to call them on
// every GPU.
#[test]
fn warp_has_no_low_latency_mode() {
    let gpu = Gpu::new(AdapterChoice::Warp).unwrap();
    let mut session = Session::start().unwrap();
    session.supports(sl::FEATURE_REFLEX, luid(&gpu)).unwrap();
    session.set_d3d12_device(&gpu.device, true).unwrap();
    let reflex = session.reflex().unwrap();
    assert_eq!(reflex.state().unwrap(), State::default());
    reflex.set_options(Options::capped(115.0, true)).unwrap();
    let frame = reflex.frame(1).unwrap();
    reflex.sleep(frame).unwrap();
    reflex.mark(frame, Marker::SimulationStart).unwrap();
}
