use std::ptr::null_mut;
use std::time::{Duration, Instant};

use graphics::{AdapterChoice, Gpu, PRESENT_ARGUMENTS, frame_can_begin, present_then_signal, wait_for_frame};
use windows_bindings_raw::{CloseHandle, CreateEventW, D3D12_FENCE_FLAG_NONE, ID3D12Fence, INFINITE};
use windows_core::{Error, HRESULT, PCWSTR};

const FAILED: HRESULT = HRESULT(0x887A0001_u32 as i32);

const ALLOW_TEARING: u32 = 0x200;

#[test]
fn frames_present_at_once_and_may_tear() {
    assert_eq!(PRESENT_ARGUMENTS, (0, ALLOW_TEARING));
}

#[test]
fn a_presented_frame_s_fence_value_is_kept_and_returned() {
    let mut last_frame = 3;
    let fence = present_then_signal(&mut last_frame, || Ok(()), || Ok(4), |_| panic!("waited")).unwrap();
    assert_eq!((fence, last_frame), (4, 4));
}

#[test]
fn a_frame_whose_present_fails_is_still_waited_for() {
    let waited = std::cell::Cell::new(None);
    let mut last_frame = 3;
    let result = present_then_signal(
        &mut last_frame,
        || Err(Error::from(FAILED)),
        || Ok(4),
        |value| {
            waited.set(Some(value));
            Ok(())
        },
    );
    assert_eq!(result.unwrap_err().code(), FAILED);
    assert_eq!(last_frame, 4);
    assert_eq!(waited.get(), Some(4));
}

#[test]
fn the_fence_is_signaled_after_the_present() {
    let order = std::cell::RefCell::new(Vec::new());
    let mut last_frame = 0;
    let _ = present_then_signal(
        &mut last_frame,
        || {
            order.borrow_mut().push("present");
            Err(Error::from(FAILED))
        },
        || {
            order.borrow_mut().push("signal");
            Ok(1)
        },
        |_| {
            order.borrow_mut().push("wait");
            Ok(())
        },
    );
    assert_eq!(*order.borrow(), ["present", "signal", "wait"]);
}

// Holds the GPU's queue until it's dropped. A failed assertion drops it too, or
// the Gpu's drop, which waits for the queue, would hang.
struct Hold(ID3D12Fence);

impl Hold {
    fn new(gpu: &Gpu) -> Hold {
        unsafe {
            let fence: ID3D12Fence = gpu.device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            gpu.queue.Wait(&fence, 1).ok().unwrap();
            Hold(fence)
        }
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        unsafe {
            let _ = self.0.Signal(1);
        }
    }
}

// Lets the GPU go after a while, so that a wait that ignores its time fails the
// test instead of hanging it. GPU objects are free-threaded.
struct Release(ID3D12Fence);

unsafe impl Send for Release {}

impl Release {
    fn after(hold: &Hold, wait: Duration) {
        let release = Release(hold.0.clone());
        std::thread::spawn(move || {
            std::thread::sleep(wait);
            release.signal();
        });
    }

    fn signal(&self) {
        unsafe {
            let _ = self.0.Signal(1);
        }
    }
}

#[test]
fn the_wait_for_a_frame_ends_with_its_time_while_the_gpu_is_busy() {
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    let hold = Hold::new(&gpu);
    let last_frame = gpu.signal().unwrap();
    Release::after(&hold, Duration::from_secs(5));
    let event = unsafe { CreateEventW(null_mut(), false.into(), false.into(), PCWSTR::null()) };
    assert!(!event.is_null());

    let start = Instant::now();
    let taken = wait_for_frame(&gpu, last_frame, event, None, 50).unwrap();
    let waited = start.elapsed();
    assert!(waited < Duration::from_secs(2), "{waited:?}");
    assert!(!taken);
    assert!(!gpu.is_complete(last_frame));

    // Waiting takes the waitable object's signal.
    let waitable = unsafe { CreateEventW(null_mut(), true.into(), true.into(), PCWSTR::null()) };
    let start = Instant::now();
    assert!(wait_for_frame(&gpu, last_frame, event, Some(waitable), INFINITE).unwrap());
    assert!(start.elapsed() < Duration::from_secs(2), "{:?}", start.elapsed());

    drop(hold);
    gpu.wait_for(last_frame).unwrap();
    assert!(!wait_for_frame(&gpu, last_frame, event, None, INFINITE).unwrap());
    unsafe {
        let _ = CloseHandle(event);
        let _ = CloseHandle(waitable);
    }
}

#[test]
fn a_frame_begins_only_once_the_gpu_has_finished_the_last() {
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    let hold = Hold::new(&gpu);
    let last_frame = gpu.signal().unwrap();
    assert!(!frame_can_begin(true, &gpu, last_frame));

    drop(hold);
    gpu.wait_for(last_frame).unwrap();
    assert!(frame_can_begin(true, &gpu, last_frame));
    assert!(!frame_can_begin(false, &gpu, last_frame));
}
