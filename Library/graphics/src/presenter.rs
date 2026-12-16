// A window's swap chain, paced for the lowest input latency:
//
// - It has a frame latency waitable object and a maximum frame latency of 1,
//   and only one frame is on the GPU at a time, so no frame waits behind
//   another in DXGI's queue.
// - `poll_ready` says, without blocking, whether the GPU has finished the
//   previous frame and DXGI can take another. The main loop polls it while it
//   handles window messages, and reads input only once it's ready, so no input
//   ages during the wait.
// - With vertical sync on, as a presenter starts, frames wait for the
//   screen's refresh, and never tear, so a program draws no faster than the
//   screen shows.
// - With it off, frames present without waiting, and may tear: a frame can
//   reach the screen mid-refresh when Windows flips it straight there, like
//   in borderless fullscreen. There's no way between the two, of frames that
//   don't wait and don't tear either.

use windows_api::check_handle;
use windows_api_raw::*;
use windows_core::{BOOL, Error, Interface, Result};

use crate::resources::{DescriptorHeap, command_list, create_target_views, execute, transition};
use crate::{Frame, Gpu, TARGET_FORMAT};

const BUFFER_COUNT: u32 = 2;

// The swap chain's flags, which ResizeBuffers must be given again.
const FLAGS: u32 = DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT as u32 | DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING as u32;

pub struct Presenter {
    // Streamline's proxy, with Streamline: Present, ResizeBuffers, GetBuffer
    // and GetCurrentBackBufferIndex are what Streamline hooks.
    swap_chain: IDXGISwapChain3,
    waitable: HANDLE,
    buffers: Vec<ID3D12Resource>,
    views: DescriptorHeap,
    allocator: ID3D12CommandAllocator,
    list: ID3D12GraphicsCommandList,
    width: u32,
    height: u32,
    // The GPU's fence, and an event to wait on it with, so that the swap
    // chain and its buffers go only once the GPU is done with the last
    // frame, however the main loop ends.
    fence: ID3D12Fence,
    fence_event: HANDLE,
    // What the fence reaches once the GPU finishes the last frame presented.
    last_frame: u64,
    // Whether the waitable object was signaled since the last frame began.
    // Waiting on it takes the signal, so it's remembered until the frame.
    waitable_signaled: bool,
    // The performance counter right before the last Present call.
    present_time: i64,
    // Whether frames wait for vertical sync, which `set_vsync` switches.
    vsync: bool,
}

impl Presenter {
    // Fails where Windows can't present frames that tear, which frames
    // without vertical sync need.
    pub fn new(gpu: &Gpu, window: HWND, width: u32, height: u32) -> Result<Self> {
        unsafe {
            if !tearing_supported(&gpu.factory) {
                return Err(Error::new(
                    E_FAIL,
                    "Windows can't present frames that tear here, which frames without vertical sync need.",
                ));
            }
            let description = DXGI_SWAP_CHAIN_DESC1 {
                Width: width.max(1),
                Height: height.max(1),
                Format: TARGET_FORMAT,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE(DXGI_USAGE_RENDER_TARGET_OUTPUT),
                BufferCount: BUFFER_COUNT,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                Flags: FLAGS,
                ..Default::default()
            };
            // With Streamline, the swap chain is its proxy, for Present and
            // the rest of what it hooks, and the native swap chain takes
            // every other call.
            let swap_chain: IDXGISwapChain3 = gpu
                .swap_chain_factory()
                .CreateSwapChainForHwnd(gpu.swap_chain_queue(), window, &description, None, None)?
                .cast()?;
            let native = gpu.native(&swap_chain)?;
            // DXGI would otherwise watch the window's messages, and switch it
            // to fullscreen with SetFullscreenState on Alt+Enter, which
            // changes the display's mode, as Direct3D 12 has no exclusive
            // fullscreen. The programs handle their window themselves, which
            // is borderless fullscreen.
            gpu.factory
                .MakeWindowAssociation(window, (DXGI_MWA_NO_WINDOW_CHANGES | DXGI_MWA_NO_ALT_ENTER) as u32)
                .ok()?;
            native.SetMaximumFrameLatency(1).ok()?;
            let waitable = native.GetFrameLatencyWaitableObject();
            let views = DescriptorHeap::new(&gpu.device, D3D12_DESCRIPTOR_HEAP_TYPE_RTV, BUFFER_COUNT * 2, false)?;
            let (allocator, list) = command_list(&gpu.device)?;
            let fence_event = CreateEventW(None, false, false, None);
            check_handle(fence_event.0)?;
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
                vsync: true,
            };
            presenter.create_views(gpu)?;
            Ok(presenter)
        }
    }

    // Makes frames wait for vertical sync, which paces them at the display's
    // refresh rate instead of as fast as the GPU goes, so that they don't
    // keep the GPU busy, and they don't tear. A presenter starts with it on.
    // Off, frames present at once, and may tear.
    pub fn set_vsync(&mut self, vsync: bool) {
        self.vsync = vsync;
    }

    // Whether frames wait for vertical sync.
    pub fn vsync(&self) -> bool {
        self.vsync
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    // Makes the back buffers the window's new size. Waits for the GPU.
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

    // Whether a frame can begin now: the GPU has finished the last one, and
    // DXGI's queue has room. Never blocks.
    pub fn poll_ready(&mut self, gpu: &Gpu) -> bool {
        if !self.waitable_signaled {
            self.waitable_signaled = unsafe { WaitForSingleObject(self.waitable, 0) } == WAIT_OBJECT_0 as u32;
        }
        frame_can_begin(self.waitable_signaled, gpu, self.last_frame)
    }

    // Waits, without spinning, until the GPU finishes the last frame or DXGI
    // has room for another, a window message comes, or the milliseconds pass,
    // whichever is first, so that a long frame, like one at the GPU's idle
    // priority behind a game's, holds up neither the window's messages nor
    // the main loop. With vertical sync, a frame can't begin before the last
    // one has gone to the screen anyway, so waiting instead of polling costs
    // only the thread's wake-up. The main loop polls again after it, as a
    // frame needs both.
    pub fn wait_ready(&mut self, gpu: &Gpu, milliseconds: u32) -> Result<()> {
        let waitable = (!self.waitable_signaled).then_some(self.waitable);
        if wait_for_frame(gpu, self.last_frame, self.fence_event, waitable, milliseconds)? {
            self.waitable_signaled = true;
        }
        Ok(())
    }

    // Waits, without spinning, until DXGI's frame latency waitable object
    // signals that the last frame is on the screen, and its queue has room,
    // or a window message comes, or the milliseconds pass, whichever is
    // first, for a frame pacer that needs to know when the frame got there.
    // Says whether it took the signal in this wait, as the frame got there,
    // or had before, when it isn't known when, or hasn't.
    pub fn wait_shown(&mut self, milliseconds: u32) -> Shown {
        if self.waitable_signaled {
            return Shown::Before;
        }
        let handles = [self.waitable];
        let result = unsafe { MsgWaitForMultipleObjects(Some(&handles), false, milliseconds, QS_ALLINPUT as u32) };
        self.waitable_signaled = result == WAIT_OBJECT_0 as u32;
        if self.waitable_signaled { Shown::Now } else { Shown::NotYet }
    }

    // Begins a frame in the back buffer, once poll_ready says so. The back
    // buffer is in the render target state.
    pub fn begin(&mut self) -> Result<Frame> {
        self.waitable_signaled = false;
        unsafe {
            self.allocator.Reset().ok()?;
            self.list.Reset(&self.allocator, None).ok()?;
            let index = self.swap_chain.GetCurrentBackBufferIndex() as usize;
            let target = self.buffers[index].clone();
            self.list.ResourceBarrier(&[transition(
                &target,
                D3D12_RESOURCE_STATE_PRESENT,
                D3D12_RESOURCE_STATE_RENDER_TARGET,
            )]);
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

    // The performance counter right before the last frame's Present call,
    // which input latency measures to and from.
    pub fn present_time(&self) -> i64 {
        self.present_time
    }

    // Submits the frame's commands and presents it. Returns the fence value
    // that the GPU signals once it has drawn the frame, which the presenter
    // waits for before it lets go of the frame's buffers, even when Present
    // fails. A failed Present waits for it before it returns its error, so
    // that what the frame's commands use, like a Readback that copies its
    // pixels, can go as the error ends the frame.
    pub fn present(&mut self, gpu: &mut Gpu, frame: Frame) -> Result<u64> {
        self.present_marked(gpu, frame, |_| {})
    }

    // As `present`, and says to `mark` where the frame is as it goes, for a
    // latency marker like NVIDIA Reflex's: its commands are on the GPU, and
    // right before and after its Present call. Not if the commands fail to
    // go to the GPU.
    pub fn present_marked(&mut self, gpu: &mut Gpu, frame: Frame, mut mark: impl FnMut(PresentStep)) -> Result<u64> {
        unsafe {
            frame.list.ResourceBarrier(&[transition(
                &frame.target,
                D3D12_RESOURCE_STATE_RENDER_TARGET,
                D3D12_RESOURCE_STATE_PRESENT,
            )]);
            frame.list.Close().ok()?;
            execute(&gpu.queue, &frame.list)?;
            mark(PresentStep::Submitted);
            let (interval, flags) = present_arguments(self.vsync);
            mark(PresentStep::Presenting);
            let _ = QueryPerformanceCounter(&mut self.present_time);
            let swap_chain = &self.swap_chain;
            // Present's DXGI_STATUS codes are successes, which change nothing
            // here. A flip model swap chain never returns DXGI_STATUS_OCCLUDED.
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

// Where `Presenter::present_marked` is with a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresentStep {
    // The frame's commands are on the GPU, and it's about to present.
    Submitted,
    // Right before its Present call.
    Presenting,
    // Right after it, whether it succeeded or not.
    Presented,
}

// What a wait for the last frame to reach the screen found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    // DXGI said so during the wait: the frame got there just now.
    Now,
    // DXGI had said so before the wait, at a time that isn't known.
    Before,
    // Not yet: a window message came, or the time ran out.
    NotYet,
}

// Whether a frame can begin: DXGI's queue has room for it, and the GPU has
// signaled `last_frame`, the fence value after the last frame's commands.
// Room in DXGI's queue is DXGI's promise about presents; that the GPU has
// finished the last frame's commands is the fence's. As soon as a frame
// begins, its drawing rewrites what the last frame's commands read, like the
// interface's upload buffer and the 3D views' constants, and lets go of what
// it replaces, like a depth buffer of the old size, so it mustn't begin
// before then.
pub fn frame_can_begin(dxgi_ready: bool, gpu: &Gpu, last_frame: u64) -> bool {
    dxgi_ready && gpu.is_complete(last_frame)
}

// Waits, without spinning, in one wait, until the GPU has signaled
// `last_frame`, the fence value after the last frame's commands, which sets
// `event`, or `waitable`, DXGI's frame latency waitable object, is signaled,
// unless it's None, or a window message comes, or the milliseconds pass,
// whichever is first. Returns whether it took the waitable object's signal,
// as waiting on it does. Doesn't wait once the GPU has finished, without a
// waitable object. The fence may set `event` after a wait that ended
// otherwise, so a wait on it must check the fence again after it wakes.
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
    let result = unsafe { MsgWaitForMultipleObjects(Some(&handles), false, milliseconds, QS_ALLINPUT as u32) };
    Ok(waitable.is_some() && result == WAIT_OBJECT_0 as u32)
}

// Present's sync interval and flags: with vertical sync, the frame waits for
// the screen's next refresh, and without it, it goes at once, and may tear.
pub fn present_arguments(vsync: bool) -> (u32, u32) {
    if vsync { (1, 0) } else { (0, DXGI_PRESENT_ALLOW_TEARING) }
}

// Whether Windows can present frames that tear, which both the display
// driver and Windows must support.
fn tearing_supported(factory: &IDXGIFactory6) -> bool {
    let mut supported = BOOL(0);
    let size = size_of::<BOOL>() as u32;
    let result = unsafe { factory.CheckFeatureSupport(DXGI_FEATURE_PRESENT_ALLOW_TEARING, &mut supported as *mut BOOL as *mut _, size) };
    result.is_ok() && supported.as_bool()
}

// Presents, then has the GPU signal the fence after the frame's commands,
// which are on the GPU already, and keeps the value in `last_frame`, whether
// the present succeeded or not, so that whatever lets go of the frame's
// resources waits for the value however the frame ended. Returns the value,
// or the present's error, once `wait` has waited for the value: the error
// ends the main loop, which lets go of what the frame's commands use as it
// goes, like a Readback's buffer, which the GPU may still be copying into.
pub fn present_then_signal(
    last_frame: &mut u64,
    present: impl FnOnce() -> Result<()>,
    signal: impl FnOnce() -> Result<u64>,
    wait: impl FnOnce(u64) -> Result<()>,
) -> Result<u64> {
    let presented = present();
    *last_frame = signal()?;
    if presented.is_err() {
        // The present's error says more than the wait's would.
        let _ = wait(*last_frame);
    }
    presented.map(|()| *last_frame)
}

// An error, with why the device was removed, if it was, which
// DXGI_ERROR_DEVICE_REMOVED and DXGI_ERROR_DEVICE_RESET don't say.
fn with_removed_reason(gpu: &Gpu, error: windows_core::Error) -> windows_core::Error {
    let reason = unsafe { gpu.device.GetDeviceRemovedReason() };
    if reason.is_ok() {
        return error;
    }
    windows_core::Error::new(error.code(), format!("{} The device was removed: {}", error.message(), windows_core::Error::from(reason)))
}

impl Drop for Presenter {
    fn drop(&mut self) {
        // The swap chain and its buffers go now, so the GPU must be done
        // with the last frame first, whichever way the main loop ended:
        // releasing what a frame still draws with makes its shaders fault,
        // which NVIDIA's driver logs, and which stutters every app on the
        // GPU. The fence can set the event for a wait_ready that ended
        // otherwise, after it, so the fence is checked again on every wake.
        unsafe {
            while self.fence.GetCompletedValue() < self.last_frame
                && self.fence.SetEventOnCompletion(self.last_frame, self.fence_event).is_ok()
            {
                WaitForSingleObject(self.fence_event, INFINITE);
            }
            let _ = CloseHandle(self.fence_event);
            let _ = CloseHandle(self.waitable);
        }
        // The back buffers hold the native swap chain, so they go before the
        // swap chain does: Streamline's proxy, with Streamline, expects to
        // let go of the native swap chain's last reference itself.
        self.buffers.clear();
    }
}
