// A window's swap chain, paced for the lowest input latency: the maximum frame
// latency is 1, and only one frame is on the GPU at a time, so no frame waits
// behind another. The main loop reads input only once `poll_ready` says that a
// frame can begin, so no input ages during the wait.

use windows_api::check_handle;
use windows_bindings_raw::*;
use windows_core::{BOOL, Error, Interface, PCWSTR, Result};

use crate::resources::{DescriptorHeap, command_list, create_target_views, execute, transition};
use crate::{Frame, Gpu, TARGET_FORMAT};

const BUFFER_COUNT: u32 = 2;

// ResizeBuffers must be given these again.
const FLAGS: u32 = DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT as u32 | DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING as u32;

pub struct Presenter {
    // Streamline's proxy, with Streamline.
    swap_chain: IDXGISwapChain3,
    waitable: HANDLE,
    buffers: Vec<ID3D12Resource>,
    views: DescriptorHeap,
    allocator: ID3D12CommandAllocator,
    list: ID3D12GraphicsCommandList,
    width: u32,
    height: u32,
    fence: ID3D12Fence,
    fence_event: HANDLE,
    // The fence's value once the GPU finishes the last frame.
    last_frame: u64,
    // Waiting on the waitable object takes its signal, so it's remembered until
    // the next frame.
    waitable_signaled: bool,
    // The performance counter right before the last Present call.
    present_time: i64,
}

impl Presenter {
    pub fn new(gpu: &Gpu, window: HWND, width: u32, height: u32) -> Result<Self> {
        unsafe {
            if !tearing_supported(&gpu.factory) {
                return Err(Error::new(
                    E_FAIL,
                    "Windows can't present frames that tear here, which every frame asks for.",
                ));
            }
            let description = DXGI_SWAP_CHAIN_DESC1 {
                Width: width.max(1),
                Height: height.max(1),
                Format: TARGET_FORMAT,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: BUFFER_COUNT,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                Flags: FLAGS,
                ..Default::default()
            };
            // With Streamline, this is its proxy, for the calls that Streamline
            // hooks. The native swap chain takes the rest.
            let swap_chain: IDXGISwapChain3 = gpu
                .swap_chain_factory()
                .CreateSwapChainForHwnd(gpu.swap_chain_queue(), window, &description, None, None)?
                .cast()?;
            let native = gpu.native(&swap_chain)?;
            // DXGI would otherwise go fullscreen on Alt+Enter, and change the
            // display's mode.
            gpu.factory
                .MakeWindowAssociation(window, (DXGI_MWA_NO_WINDOW_CHANGES | DXGI_MWA_NO_ALT_ENTER) as u32)
                .ok()?;
            native.SetMaximumFrameLatency(1).ok()?;
            let waitable = native.GetFrameLatencyWaitableObject();
            let views = DescriptorHeap::new(&gpu.device, D3D12_DESCRIPTOR_HEAP_TYPE_RTV, BUFFER_COUNT * 2, false)?;
            let (allocator, list) = command_list(&gpu.device)?;
            let fence_event = CreateEventW(std::ptr::null_mut(), false.into(), false.into(), PCWSTR::null());
            check_handle(fence_event)?;
            let mut presenter = Self {
                swap_chain,
                waitable,
                buffers: Vec::new(),
                views,
                allocator,
                list,
                width: description.Width,
                height: description.Height,
                fence: gpu.fence(),
                fence_event,
                last_frame: 0,
                waitable_signaled: false,
                present_time: 0,
            };
            presenter.create_views(gpu)?;
            Ok(presenter)
        }
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn resize(&mut self, gpu: &mut Gpu, width: u32, height: u32) -> Result<()> {
        let (width, height) = (width.max(1), height.max(1));
        if (width, height) == (self.width, self.height) {
            return Ok(());
        }
        gpu.flush()?;
        self.buffers.clear();
        unsafe {
            self.swap_chain
                .ResizeBuffers(BUFFER_COUNT, width, height, TARGET_FORMAT, FLAGS)
                .ok()?;
        }
        self.width = width;
        self.height = height;
        self.create_views(gpu)
    }

    fn create_views(&mut self, gpu: &Gpu) -> Result<()> {
        unsafe {
            for index in 0..BUFFER_COUNT {
                let buffer: ID3D12Resource = self.swap_chain.GetBuffer(index)?;
                create_target_views(&gpu.device, &buffer, &self.views, index as usize * 2);
                self.buffers.push(buffer);
            }
        }
        Ok(())
    }

    pub fn poll_ready(&mut self, gpu: &Gpu) -> bool {
        if !self.waitable_signaled {
            self.waitable_signaled = unsafe { WaitForSingleObject(self.waitable, 0) } == WAIT_OBJECT_0.0 as u32;
        }
        frame_can_begin(self.waitable_signaled, gpu, self.last_frame)
    }

    // Returns early for a window message, so that a long frame doesn't hold up
    // the window's messages. poll_ready must be checked again after it.
    pub fn wait_ready(&mut self, gpu: &Gpu, milliseconds: u32) -> Result<()> {
        let waitable = (!self.waitable_signaled).then_some(self.waitable);
        if wait_for_frame(gpu, self.last_frame, self.fence_event, waitable, milliseconds)? {
            self.waitable_signaled = true;
        }
        Ok(())
    }

    // Only once poll_ready says so.
    pub fn begin(&mut self) -> Result<Frame> {
        self.waitable_signaled = false;
        unsafe {
            self.allocator.Reset().ok()?;
            self.list.Reset(&self.allocator, None).ok()?;
            let index = self.swap_chain.GetCurrentBackBufferIndex() as usize;
            let target = self.buffers[index].clone();
            self.list.ResourceBarrier(1, &transition(
                &target,
                D3D12_RESOURCE_STATE_PRESENT,
                D3D12_RESOURCE_STATE_RENDER_TARGET,
            ));
            Ok(Frame {
                list: self.list.clone(),
                target,
                view: self.views.cpu(index * 2),
                srgb_view: self.views.cpu(index * 2 + 1),
                width: self.width,
                height: self.height,
            })
        }
    }

    pub fn present_time(&self) -> i64 {
        self.present_time
    }

    // Returns the fence value that the GPU signals once it has drawn the frame.
    pub fn present(&mut self, gpu: &mut Gpu, frame: Frame) -> Result<u64> {
        self.present_marked(gpu, frame, |_| {})
    }

    // Calls `mark` at each step, for latency markers like NVIDIA Reflex's.
    pub fn present_marked(&mut self, gpu: &mut Gpu, frame: Frame, mut mark: impl FnMut(PresentStep)) -> Result<u64> {
        unsafe {
            frame.list.ResourceBarrier(1, &transition(
                &frame.target,
                D3D12_RESOURCE_STATE_RENDER_TARGET,
                D3D12_RESOURCE_STATE_PRESENT,
            ));
            frame.list.Close().ok()?;
            execute(&gpu.queue, &frame.list)?;
            mark(PresentStep::Submitted);
            let (interval, flags) = PRESENT_ARGUMENTS;
            mark(PresentStep::Presenting);
            let _ = QueryPerformanceCounter((&raw mut self.present_time).cast());
            let swap_chain = &self.swap_chain;
            // DXGI_STATUS codes are successes, which change nothing here.
            let present = || {
                let presented = swap_chain.Present(interval, flags).ok();
                mark(PresentStep::Presented);
                presented
            };
            let gpu = std::cell::RefCell::new(gpu);
            let presented = present_then_signal(
                &mut self.last_frame,
                present,
                || gpu.borrow_mut().signal(),
                |value| gpu.borrow().wait_for(value),
            );
            presented.map_err(|error| with_removed_reason(&gpu.borrow(), error))
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresentStep {
    // The commands are on the GPU.
    Submitted,
    Presenting,
    // Even if Present failed.
    Presented,
}

// Room in DXGI's queue doesn't mean that the GPU has finished the last frame's
// commands. A new frame rewrites and releases what those read, so it must wait
// for the fence too.
pub fn frame_can_begin(dxgi_ready: bool, gpu: &Gpu, last_frame: u64) -> bool {
    dxgi_ready && gpu.is_complete(last_frame)
}

// Waits until the GPU signals `last_frame`, which sets `event`, `waitable` is
// signaled, a window message comes, or the time passes. Returns whether it took
// the waitable object's signal. The fence may set `event` after a wait that
// ended otherwise, so a wait on it must check the fence again.
pub fn wait_for_frame(gpu: &Gpu, last_frame: u64, event: HANDLE, waitable: Option<HANDLE>, milliseconds: u32) -> Result<bool> {
    let mut handles = Vec::with_capacity(2);
    handles.extend(waitable);
    if !gpu.is_complete(last_frame) {
        unsafe { gpu.fence().SetEventOnCompletion(last_frame, event).ok()? };
        handles.push(event);
    }
    if handles.is_empty() {
        return Ok(false);
    }
    let result = unsafe {
        MsgWaitForMultipleObjects(handles.len() as u32, handles.as_ptr(), false.into(), milliseconds, QS_ALLINPUT as u32)
    };
    Ok(waitable.is_some() && result == WAIT_OBJECT_0.0 as u32)
}

// Present's sync interval and flags.
pub const PRESENT_ARGUMENTS: (u32, u32) = (0, DXGI_PRESENT_ALLOW_TEARING);

fn tearing_supported(factory: &IDXGIFactory6) -> bool {
    let mut supported = BOOL(0);
    let size = size_of::<BOOL>() as u32;
    let result = unsafe { factory.CheckFeatureSupport(DXGI_FEATURE_PRESENT_ALLOW_TEARING, &mut supported as *mut BOOL as *mut _, size) };
    result.is_ok() && supported.as_bool()
}

// Signals and keeps the fence value even if the present failed, so that
// whatever frees the frame's resources can wait for it. A failed present waits
// before it returns, as its error ends the main loop, which frees what the
// frame's commands use.
pub fn present_then_signal(
    last_frame: &mut u64,
    present: impl FnOnce() -> Result<()>,
    signal: impl FnOnce() -> Result<u64>,
    wait: impl FnOnce(u64) -> Result<()>,
) -> Result<u64> {
    let presented = present();
    *last_frame = signal()?;
    if presented.is_err() {
        let _ = wait(*last_frame);
    }
    presented.map(|()| *last_frame)
}

// DXGI_ERROR_DEVICE_REMOVED and DXGI_ERROR_DEVICE_RESET don't say why.
fn with_removed_reason(gpu: &Gpu, error: windows_core::Error) -> windows_core::Error {
    let reason = unsafe { gpu.device.GetDeviceRemovedReason() };
    if reason.is_ok() {
        return error;
    }
    windows_core::Error::new(error.code(), format!("{} The device was removed: {}", error.message(), windows_core::Error::from(reason)))
}

impl Drop for Presenter {
    fn drop(&mut self) {
        // Releasing what a frame still draws with makes its shaders fault,
        // which stutters every app on the GPU. A wait_ready that ended
        // otherwise may set the event late, so the loop checks the fence.
        unsafe {
            while self.fence.GetCompletedValue() < self.last_frame
                && self.fence.SetEventOnCompletion(self.last_frame, self.fence_event).is_ok()
            {
                WaitForSingleObject(self.fence_event, INFINITE);
            }
            let _ = CloseHandle(self.fence_event);
            let _ = CloseHandle(self.waitable);
        }
        // Streamline's proxy expects to release the native swap chain's last
        // reference itself, and the back buffers hold one.
        self.buffers.clear();
    }
}
