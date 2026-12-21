// Draws the program's frames with Direct3D 12. A frame can begin once DXGI can
// take another one, and the GPU has finished the last one, as it records its
// commands into the same memory.

use std::mem::ManuallyDrop;
use std::ptr::null_mut;

use windows_api::create;
use windows_bindings_raw::*;
use windows_core::{Error, Interface, PCWSTR, Result};

const BUFFER_COUNT: u32 = 2;

const SWAP_CHAIN_FLAGS: u32 = DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT as u32
    | DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING as u32;

pub struct Renderer {
    queue: ID3D12CommandQueue,
    swap_chain: IDXGISwapChain3,
    // Signaled when DXGI can take another frame.
    frame_latency_waitable: HANDLE,
    // Waiting on the waitable object takes its signal, so it's remembered until
    // the next frame.
    frame_latency_signaled: bool,
    buffers: Vec<ID3D12Resource>,
    views: ID3D12DescriptorHeap,
    view_size: usize,
    allocator: ID3D12CommandAllocator,
    list: ID3D12GraphicsCommandList,
    // The GPU sets it to a value once it has finished everything before that in
    // the queue.
    fence: ID3D12Fence,
    fence_value: u64,
    // Set once the fence reaches a value, for a thread to wait on.
    fence_event: HANDLE,
    info_queue: Option<ID3D12InfoQueue>,
}

impl Renderer {
    pub fn new(window: HWND) -> Result<Renderer> {
        unsafe {
            let debug = cfg!(debug_assertions) && enable_debug_layer();
            let factory: IDXGIFactory6 = create(|iid, factory| CreateDXGIFactory2(0, iid, factory))?;
            // The GPU that the window's display is plugged into. Another one's
            // frames would have to be copied to this one first.
            let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST as u32);
            let adapter = adapter_of_monitor(&factory, monitor)?;
            let device: ID3D12Device =
                create(|iid, device| D3D12CreateDevice(adapter.as_raw(), D3D_FEATURE_LEVEL_11_0, iid, device))?;
            let queue: ID3D12CommandQueue =
                device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
                    Type: D3D12_COMMAND_LIST_TYPE_DIRECT,
                    ..Default::default()
                })?;

            let description = DXGI_SWAP_CHAIN_DESC1 {
                // 0: as big as the window's client area.
                Width: 0,
                Height: 0,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: BUFFER_COUNT,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                Flags: SWAP_CHAIN_FLAGS,
                ..Default::default()
            };
            let swap_chain: IDXGISwapChain3 = factory
                .CreateSwapChainForHwnd(&queue, window, &description, None, None)?
                .cast()?;
            // DXGI would otherwise switch the display's mode on Alt+Enter.
            factory
                .MakeWindowAssociation(
                    window,
                    (DXGI_MWA_NO_WINDOW_CHANGES | DXGI_MWA_NO_ALT_ENTER) as u32,
                )
                .ok()?;
            // No frame waits behind another in DXGI's queue.
            swap_chain.SetMaximumFrameLatency(1).ok()?;
            let frame_latency_waitable = swap_chain.GetFrameLatencyWaitableObject();

            let views: ID3D12DescriptorHeap =
                device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
                    NumDescriptors: BUFFER_COUNT,
                    ..Default::default()
                })?;
            let view_size =
                device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV) as usize;
            let mut buffers = Vec::new();
            for index in 0..BUFFER_COUNT {
                let buffer: ID3D12Resource = swap_chain.GetBuffer(index)?;
                let view = D3D12_CPU_DESCRIPTOR_HANDLE {
                    ptr: views.GetCPUDescriptorHandleForHeapStart().ptr
                        + index as usize * view_size,
                };
                device.CreateRenderTargetView(&buffer, None, view);
                buffers.push(buffer);
            }

            let allocator: ID3D12CommandAllocator =
                device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
            let list: ID3D12GraphicsCommandList =
                device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None)?;
            // A list starts out recording, and must be closed for draw_frame's
            // Reset.
            list.Close().ok()?;

            let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
            let fence_event = CreateEventW(null_mut(), false.into(), false.into(), PCWSTR::null());
            if fence_event.is_null() {
                return Err(Error::from_thread());
            }

            let info_queue = if debug { device.cast().ok() } else { None };
            Ok(Renderer {
                queue,
                swap_chain,
                frame_latency_waitable,
                frame_latency_signaled: false,
                buffers,
                views,
                view_size,
                allocator,
                list,
                fence,
                fence_value: 0,
                fence_event,
                info_queue,
            })
        }
    }

    pub fn poll_ready(&mut self) -> bool {
        if !self.frame_latency_signaled {
            // A wait of 0 milliseconds only checks.
            let wait = unsafe { WaitForSingleObject(self.frame_latency_waitable, 0) };
            self.frame_latency_signaled = wait == WAIT_OBJECT_0.0 as u32;
        }
        self.frame_latency_signaled && self.gpu_finished()
    }

    // Waits until DXGI can take another frame, the GPU finishes the last one,
    // or a message comes. A frame needs both of the first two, so check
    // poll_ready again after it.
    pub fn wait_ready(&mut self) -> Result<()> {
        unsafe {
            let mut handles = Vec::new();
            if !self.frame_latency_signaled {
                handles.push(self.frame_latency_waitable);
            }
            if !self.gpu_finished() {
                self.fence
                    .SetEventOnCompletion(self.fence_value, self.fence_event)
                    .ok()?;
                handles.push(self.fence_event);
            }
            if handles.is_empty() {
                return Ok(());
            }
            let wait = MsgWaitForMultipleObjects(
                handles.len() as u32,
                handles.as_ptr(),
                false.into(),
                INFINITE,
                QS_ALLINPUT as u32,
            );
            // The wait took the waitable object's signal if that ended it.
            if !self.frame_latency_signaled && wait == WAIT_OBJECT_0.0 as u32 {
                self.frame_latency_signaled = true;
            }
        }
        Ok(())
    }

    // Only once poll_ready says so.
    pub fn draw_frame(&mut self, color: [f32; 4]) -> Result<()> {
        self.frame_latency_signaled = false;
        unsafe {
            self.allocator.Reset().ok()?;
            self.list.Reset(&self.allocator, None).ok()?;
            let index = self.swap_chain.GetCurrentBackBufferIndex() as usize;
            let buffer = &self.buffers[index];
            let view = D3D12_CPU_DESCRIPTOR_HANDLE {
                ptr: self.views.GetCPUDescriptorHandleForHeapStart().ptr + index * self.view_size,
            };
            self.list.ResourceBarrier(1, &transition(
                buffer,
                D3D12_RESOURCE_STATE_PRESENT,
                D3D12_RESOURCE_STATE_RENDER_TARGET,
            ));
            self.list.ClearRenderTargetView(view, color.as_ptr(), 0, core::ptr::null());
            self.list.ResourceBarrier(1, &transition(
                buffer,
                D3D12_RESOURCE_STATE_RENDER_TARGET,
                D3D12_RESOURCE_STATE_PRESENT,
            ));
            self.list.Close().ok()?;

            self.queue.ExecuteCommandLists(1, &Some(self.list.cast()?));
            self.swap_chain
                .Present(0, DXGI_PRESENT_ALLOW_TEARING)
                .ok()?;
        }

        self.signal()?;
        self.print_debug_messages();
        Ok(())
    }

    fn signal(&mut self) -> Result<()> {
        self.fence_value += 1;
        unsafe { self.queue.Signal(&self.fence, self.fence_value).ok() }
    }

    fn gpu_finished(&self) -> bool {
        unsafe { self.fence.GetCompletedValue() >= self.fence_value }
    }

    fn wait_for_gpu(&mut self) -> Result<()> {
        self.signal()?;
        // The event may be set already, for an earlier value that wait_ready
        // waited for, so the fence is checked again after each wait.
        while !self.gpu_finished() {
            unsafe {
                self.fence
                    .SetEventOnCompletion(self.fence_value, self.fence_event)
                    .ok()?;
                WaitForSingleObject(self.fence_event, INFINITE);
            }
        }
        Ok(())
    }

    fn print_debug_messages(&self) {
        let Some(queue) = &self.info_queue else {
            return;
        };
        unsafe {
            for index in 0..queue.GetNumStoredMessagesAllowedByRetrievalFilter() {
                let mut length = 0;
                if queue.GetMessage(index, None, &mut length).is_err() || length == 0 {
                    continue;
                }
                // The description follows D3D12_MESSAGE in one allocation, in
                // u64s for its alignment.
                let mut bytes = vec![0u64; length.div_ceil(8)];
                let message = bytes.as_mut_ptr() as *mut D3D12_MESSAGE;
                if queue.GetMessage(index, Some(message), &mut length).is_err() {
                    continue;
                }
                let message = &*message;
                let text = std::slice::from_raw_parts(
                    message.pDescription as *const u8,
                    message.DescriptionByteLength.saturating_sub(1),
                );
                eprintln!("D3D12: {}", String::from_utf8_lossy(text));
            }
            queue.ClearStoredMessages();
        }
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        // The GPU must be done with the buffers before they go.
        let _ = self.wait_for_gpu();
        // A frame that failed didn't get to write its messages.
        self.print_debug_messages();
        unsafe {
            let _ = CloseHandle(self.fence_event);
            let _ = CloseHandle(self.frame_latency_waitable);
        }
    }
}

unsafe fn adapter_of_monitor(factory: &IDXGIFactory6, monitor: HMONITOR) -> Result<IDXGIAdapter> {
    unsafe {
        let mut adapter_index = 0;
        while let Ok(adapter) = factory.EnumAdapterByGpuPreference::<IDXGIAdapter>(
            adapter_index,
            DXGI_GPU_PREFERENCE_UNSPECIFIED,
        ) {
            let mut output_index = 0;
            while let Ok(output) = adapter.EnumOutputs(output_index) {
                let mut description = DXGI_OUTPUT_DESC::default();
                output.GetDesc(&mut description).ok()?;
                if description.Monitor == monitor {
                    return Ok(adapter);
                }
                output_index += 1;
            }
            adapter_index += 1;
        }
        Err(Error::new(
            E_FAIL,
            "No GPU has the window's display as an output.",
        ))
    }
}

// Must come before the device is created. Fails without Windows' optional
// "Graphics Tools" feature.
unsafe fn enable_debug_layer() -> bool {
    unsafe {
        if let Ok(debug) = create::<ID3D12Debug>(|iid, debug| D3D12GetDebugInterface(iid, debug)) {
            debug.EnableDebugLayer();
            return true;
        }
        false
    }
}

fn transition(
    resource: &ID3D12Resource,
    before: D3D12_RESOURCE_STATES,
    after: D3D12_RESOURCE_STATES,
) -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            Transition: ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                // Copies the pointer without touching its reference count,
                // which ManuallyDrop leaves alone too.
                pResource: unsafe { std::mem::transmute_copy(resource) },
                Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                StateBefore: before,
                StateAfter: after,
            }),
        },
    }
}
