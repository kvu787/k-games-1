use graphics::{AdapterChoice, Gpu};

#[test]
fn a_gpu_without_streamline_has_no_reflex() {
    let gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    assert!(gpu.streamline().is_none());
    assert_eq!(gpu.reflex().err().unwrap(), "The GPU has no Streamline session.");
}

#[test]
fn a_gpu_with_streamline_has_reflex_and_runs_work_on_its_own_queue() {
    let mut gpu = Gpu::with_streamline(AdapterChoice::HighPerformance).unwrap();
    assert!(gpu.name.contains("NVIDIA"), "KGames needs an NVIDIA GPU, and the fastest here is {}", gpu.name);
    assert!(gpu.streamline().is_some());
    assert!(gpu.reflex().unwrap().state().unwrap().low_latency_available);
    gpu.run(|_| {}).unwrap();
    let value = gpu.signal().unwrap();
    gpu.wait_for(value).unwrap();
}

#[test]
fn reflex_ends_with_its_gpu_s_session() {
    let gpu = Gpu::with_streamline(AdapterChoice::HighPerformance).unwrap();
    let reflex = gpu.reflex().unwrap().clone();
    reflex.state().unwrap();
    drop(gpu);
    let error = reflex.state().err().unwrap();
    assert!(error.contains("its Streamline session has shut down"), "{error}");
    let gpu = Gpu::with_streamline(AdapterChoice::HighPerformance).unwrap();
    gpu.reflex().unwrap().state().unwrap();
    assert!(reflex.state().is_err());
}
