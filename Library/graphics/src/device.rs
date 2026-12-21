use std::ptr::null_mut;

use windows_api::{check_handle, create};
use windows_bindings_raw::*;
use windows_core::{Error, Interface, PCWSTR, Result};

#[derive(Clone, Copy, Debug)]
pub enum AdapterChoice {
    // The GPU that the monitor is an output of. Another one would add a copy
    // between GPUs to every frame, and keep Windows from flipping frames
    // straight to the screen.
    Monitor(HMONITOR),
    // Or WARP, if no hardware GPU works.
    HighPerformance,
    Warp,
}

// The process's GPU scheduling priority. Windows' job objects can't limit the
// GPU, so RunLightly lowers this through KGAMES_GPU_PRIORITY.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuPriority {
    Idle,
    BelowNormal,
    Normal,
    AboveNormal,
    High,
}

impl GpuPriority {
    pub fn from_name(name: &str) -> Option<GpuPriority> {
        match name {
            "Idle" => Some(GpuPriority::Idle),
            "BelowNormal" => Some(GpuPriority::BelowNormal),
            "Normal" => Some(GpuPriority::Normal),
            "AboveNormal" => Some(GpuPriority::AboveNormal),
            "High" => Some(GpuPriority::High),
            _ => None,
        }
    }

    pub fn from_environment() -> Result<GpuPriority> {
        match std::env::var("KGAMES_GPU_PRIORITY") {
            Err(_) => Ok(GpuPriority::Normal),
            Ok(value) => GpuPriority::from_name(&value).ok_or_else(|| {
                Error::new(
                    E_INVALIDARG,
                    format!("KGAMES_GPU_PRIORITY must be Idle, BelowNormal, Normal, AboveNormal or High, not {value}"),
                )
            }),
        }
    }

    fn class(self) -> D3DKMT_SCHEDULINGPRIORITYCLASS {
        match self {
            GpuPriority::Idle => D3DKMT_SCHEDULINGPRIORITYCLASS_IDLE,
            GpuPriority::BelowNormal => D3DKMT_SCHEDULINGPRIORITYCLASS_BELOW_NORMAL,
            GpuPriority::Normal => D3DKMT_SCHEDULINGPRIORITYCLASS_NORMAL,
            GpuPriority::AboveNormal => D3DKMT_SCHEDULINGPRIORITYCLASS_ABOVE_NORMAL,
            GpuPriority::High => D3DKMT_SCHEDULINGPRIORITYCLASS_HIGH,
        }
    }
}

// Applies to every device of the process. Above Normal needs administrator
// rights.
pub fn set_gpu_priority(priority: GpuPriority) -> Result<()> {
    unsafe { D3DKMTSetProcessSchedulingPriorityClass(GetCurrentProcess(), priority.class()) }.ok()
}

pub fn gpu_priority() -> Result<GpuPriority> {
    let mut class = D3DKMT_SCHEDULINGPRIORITYCLASS_NORMAL;
    unsafe { D3DKMTGetProcessSchedulingPriorityClass(GetCurrentProcess(), &mut class) }.ok()?;
    Ok([GpuPriority::Idle, GpuPriority::BelowNormal, GpuPriority::Normal, GpuPriority::AboveNormal, GpuPriority::High]
        .into_iter()
        .find(|priority| priority.class() == class)
        .unwrap_or(GpuPriority::Normal))
}

// In bytes. The budget is what the GPU's scheduler lets the process have.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VideoMemory {
    pub used: u64,
    pub budget: u64,
}

pub struct Gpu {
    // First, as NVIDIA asks for it to go before the device, queue and factory.
    streamline: Option<Streamlined>,
    // The program's own, not Streamline's proxies.
    pub factory: IDXGIFactory6,
    pub adapter: IDXGIAdapter1,
    pub name: String,
    pub device: ID3D12Device,
    pub queue: ID3D12CommandQueue,
    fence: ID3D12Fence,
    fence_event: HANDLE,
    last_signal: u64,
    setup_allocator: ID3D12CommandAllocator,
    setup_list: ID3D12GraphicsCommandList,
    info_queue: Option<ID3D12InfoQueue>,
}

impl Gpu {
    pub fn new(choice: AdapterChoice) -> Result<Self> {
        Self::make(choice, None)
    }

    // Streamline must start before the factory and the device are made. It has
    // one session for a process at a time, so this waits for another Gpu's to
    // end.
    pub fn with_streamline(choice: AdapterChoice) -> Result<Self> {
        let session = streamline::Session::start().map_err(streamline_error)?;
        Self::make(choice, Some(session))
    }

    fn make(choice: AdapterChoice, session: Option<streamline::Session>) -> Result<Self> {
        let priority = GpuPriority::from_environment()?;
        if priority != GpuPriority::Normal {
            set_gpu_priority(priority)?;
        }
        unsafe {
            let _making = MAKING.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            let debug = cfg!(debug_assertions) && *DEBUG_LAYER.get_or_init(|| enable_debug_layer());
            let flags = if debug { DXGI_CREATE_FACTORY_DEBUG as u32 } else { 0 };
            let factory: IDXGIFactory6 = create(|iid, factory| CreateDXGIFactory2(flags, iid, factory))?;
            let (adapter, device) = create_device(&factory, choice)?;
            let mut description = DXGI_ADAPTER_DESC1::default();
            adapter.GetDesc1(&mut description).ok()?;
            let name = String::from_utf16_lossy(&description.Description)
                .trim_end_matches('\0')
                .to_string();

            let streamline = session
                .map(|session| Streamlined::new(session, &factory, description.AdapterLuid, &device))
                .transpose()?;
            let queue: ID3D12CommandQueue = match &streamline {
                Some(streamlined) => streamlined.session.native(&streamlined.queue).map_err(streamline_error)?,
                None => device.CreateCommandQueue(&QUEUE)?,
            };
            let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
            let fence_event = CreateEventW(null_mut(), false.into(), false.into(), PCWSTR::null());
            check_handle(fence_event)?;
            let setup_allocator: ID3D12CommandAllocator =
                device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
            let setup_list: ID3D12GraphicsCommandList =
                device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &setup_allocator, None)?;
            setup_list.Close().ok()?;

            let info_queue = if debug { device.cast::<ID3D12InfoQueue>().ok() } else { None };
            Ok(Self {
                streamline,
                factory,
                adapter,
                name,
                device,
                queue,
                fence,
                fence_event,
                last_signal: 0,
                setup_allocator,
                setup_list,
                info_queue,
            })
        }
    }

    pub fn streamline(&self) -> Option<&streamline::Session> {
        self.streamline.as_ref().map(|streamlined| &streamlined.session)
    }

    // Or why there's none. On a GPU that isn't NVIDIA's, Streamline has Reflex,
    // but no low latency mode (see streamline::State).
    pub fn reflex(&self) -> std::result::Result<&streamline::Reflex, String> {
        let streamlined = self.streamline.as_ref().ok_or("The GPU has no Streamline session.")?;
        match &streamlined.no_reflex {
            Some(why) => Err(why.clone()),
            None => streamlined.session.reflex().ok_or_else(|| "Streamline didn't find Reflex.".to_string()),
        }
    }

    // Only swap chains are made with Streamline's proxies.
    pub(crate) fn swap_chain_factory(&self) -> &IDXGIFactory6 {
        self.streamline.as_ref().map_or(&self.factory, |streamlined| &streamlined.factory)
    }

    pub(crate) fn swap_chain_queue(&self) -> &ID3D12CommandQueue {
        self.streamline.as_ref().map_or(&self.queue, |streamlined| &streamlined.queue)
    }

    // The object behind one of Streamline's proxies, for the calls that
    // Streamline doesn't hook.
    pub(crate) fn native<T: Interface>(&self, object: &T) -> Result<T> {
        match &self.streamline {
            Some(streamlined) => streamlined.session.native(object).map_err(streamline_error),
            None => Ok(object.clone()),
        }
    }

    // Of the local segment, a discrete GPU's own memory, and the non-local one,
    // system memory that it reads across PCIe. Includes the driver's
    // allocations for the process.
    pub fn video_memory(&self) -> Result<[VideoMemory; 2]> {
        let adapter = self.adapter.cast::<IDXGIAdapter3>()?;
        let mut segments = [VideoMemory::default(); 2];
        for (segment, group) in [DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL].into_iter().enumerate() {
            let mut info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
            unsafe { adapter.QueryVideoMemoryInfo(0, group, &mut info).ok()? };
            segments[segment] = VideoMemory {
                used: info.CurrentUsage,
                budget: info.Budget,
            };
        }
        Ok(segments)
    }

    pub(crate) fn fence(&self) -> ID3D12Fence {
        self.fence.clone()
    }

    // Returns the fence value that the queue signals once the GPU finishes all
    // the work submitted so far.
    pub fn signal(&mut self) -> Result<u64> {
        self.last_signal += 1;
        unsafe { self.queue.Signal(&self.fence, self.last_signal).ok()? };
        Ok(self.last_signal)
    }

    pub fn completed(&self) -> u64 {
        unsafe { self.fence.GetCompletedValue() }
    }

    pub fn is_complete(&self, value: u64) -> bool {
        self.completed() >= value
    }

    pub fn wait_for(&self, value: u64) -> Result<()> {
        if self.is_complete(value) {
            return Ok(());
        }
        unsafe {
            self.fence.SetEventOnCompletion(value, self.fence_event).ok()?;
            WaitForSingleObject(self.fence_event, INFINITE);
        }
        Ok(())
    }

    pub fn flush(&mut self) -> Result<()> {
        let value = self.signal()?;
        self.wait_for(value)
    }

    // Runs setup work, and waits for it, so what it reads can go right after.
    pub fn run(&mut self, record: impl FnOnce(&ID3D12GraphicsCommandList)) -> Result<()> {
        unsafe {
            self.setup_allocator.Reset().ok()?;
            self.setup_list.Reset(&self.setup_allocator, None).ok()?;
            record(&self.setup_list);
            self.setup_list.Close().ok()?;
            self.queue
                .ExecuteCommandLists(1, &Some(self.setup_list.cast::<ID3D12CommandList>()?));
        }
        self.flush()?;
        self.report_messages();
        Ok(())
    }

    // Writes the debug layer's new messages to standard error, and returns how
    // many were errors.
    pub fn report_messages(&self) -> usize {
        let Some(queue) = &self.info_queue else {
            return 0;
        };
        let mut errors = 0;
        unsafe {
            for index in 0..queue.GetNumStoredMessagesAllowedByRetrievalFilter() {
                let mut length = 0;
                if queue.GetMessage(index, None, &mut length).is_err() || length == 0 {
                    continue;
                }
                // The message's text follows D3D12_MESSAGE in one allocation.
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
                let severity = match message.Severity {
                    D3D12_MESSAGE_SEVERITY_CORRUPTION => "corruption",
                    D3D12_MESSAGE_SEVERITY_ERROR => "error",
                    D3D12_MESSAGE_SEVERITY_WARNING => "warning",
                    D3D12_MESSAGE_SEVERITY_INFO => "info",
                    _ => "message",
                };
                if message.Severity <= D3D12_MESSAGE_SEVERITY_ERROR {
                    errors += 1;
                }
                eprintln!("D3D12 {severity}: {}", String::from_utf8_lossy(text));
            }
            queue.ClearStoredMessages();
        }
        errors
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        let _ = self.flush();
        unsafe {
            let _ = CloseHandle(self.fence_event);
        }
    }
}

const QUEUE: D3D12_COMMAND_QUEUE_DESC = D3D12_COMMAND_QUEUE_DESC {
    Type: D3D12_COMMAND_LIST_TYPE_DIRECT,
    Priority: 0,
    Flags: 0,
    NodeMask: 0,
};

fn streamline_error(message: String) -> Error {
    Error::new(E_FAIL, message)
}

// The proxies go before the session, as fields drop in order. A proxy queue
// points to the proxy device without holding it.
struct Streamlined {
    factory: IDXGIFactory6,
    queue: ID3D12CommandQueue,
    _device: ID3D12Device,
    no_reflex: Option<String>,
    session: streamline::Session,
}

impl Streamlined {
    fn new(mut session: streamline::Session, factory: &IDXGIFactory6, adapter: LUID, device: &ID3D12Device) -> Result<Streamlined> {
        let no_reflex = [streamline::sl::FEATURE_REFLEX, streamline::sl::FEATURE_PCL]
            .into_iter()
            .find_map(|feature| session.supports(feature, adapter).err());
        session.set_d3d12_device(device, no_reflex.is_none()).map_err(streamline_error)?;
        let proxy_factory = session.upgrade(factory).map_err(streamline_error)?;
        let proxy_device = session.upgrade(device).map_err(streamline_error)?;
        let queue: ID3D12CommandQueue = unsafe { proxy_device.CreateCommandQueue(&QUEUE)? };
        Ok(Streamlined {
            factory: proxy_factory,
            queue,
            _device: proxy_device,
            no_reflex,
            session,
        })
    }
}

// Devices are made one at a time: DXGI's debug factory sometimes fails with
// DXGI_ERROR_INVALID_CALL while another thread makes a device. The debug layer
// is turned on once, before the first device, as turning it on removes the
// devices that exist.
static MAKING: std::sync::Mutex<()> = std::sync::Mutex::new(());
static DEBUG_LAYER: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

// Fails without Windows' optional "Graphics Tools" feature.
unsafe fn enable_debug_layer() -> bool {
    unsafe {
        if let Ok(debug) = create::<ID3D12Debug>(|iid, debug| D3D12GetDebugInterface(iid, debug)) {
            debug.EnableDebugLayer();
            return true;
        }
        false
    }
}

unsafe fn create_device(
    factory: &IDXGIFactory6,
    choice: AdapterChoice,
) -> Result<(IDXGIAdapter1, ID3D12Device)> {
    unsafe {
        let mut hardware = Vec::new();
        let mut index = 0;
        while let Ok(adapter) = factory
            .EnumAdapterByGpuPreference::<IDXGIAdapter1>(index, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE)
        {
            index += 1;
            let mut description = DXGI_ADAPTER_DESC1::default();
            if adapter.GetDesc1(&mut description).is_err()
                || description.Flags & 2 /* DXGI_ADAPTER_FLAG_SOFTWARE */ != 0
            {
                continue;
            }
            hardware.push(adapter);
        }

        let mut candidates: Vec<IDXGIAdapter1> = Vec::new();
        match choice {
            AdapterChoice::Monitor(monitor) => {
                let (outputs_monitor, others): (Vec<_>, Vec<_>) = hardware
                    .into_iter()
                    .partition(|adapter| drives_monitor(adapter, monitor));
                candidates.extend(outputs_monitor);
                candidates.extend(others);
            }
            AdapterChoice::HighPerformance => candidates.extend(hardware),
            AdapterChoice::Warp => {}
        }
        candidates.push(factory.EnumWarpAdapter()?);

        let mut last_error = Error::new(E_FAIL, "no GPU supports Direct3D 12");
        for adapter in candidates {
            match create(|iid, device| D3D12CreateDevice(adapter.as_raw(), D3D_FEATURE_LEVEL_11_0, iid, device)) {
                Ok(device) => return Ok((adapter, device)),
                Err(error) => last_error = error,
            }
        }
        Err(last_error)
    }
}

unsafe fn drives_monitor(adapter: &IDXGIAdapter1, monitor: HMONITOR) -> bool {
    unsafe {
        let mut index = 0;
        loop {
            let Ok(output) = adapter.EnumOutputs(index) else {
                return false;
            };
            index += 1;
            let mut description = DXGI_OUTPUT_DESC::default();
            if output.GetDesc(&mut description).is_ok() && description.Monitor == monitor {
                return true;
            }
        }
    }
}
