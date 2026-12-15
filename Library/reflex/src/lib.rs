// NVIDIA Reflex's low latency mode, for a Direct3D 12 device, through NVAPI,
// which NVIDIA's driver installs as System32's nvapi64.dll. See README.md.
//
// nvapi64.dll exports one function, nvapi_QueryInterface, which gives the
// address of each of NVAPI's functions for its ID, from nvapi_interface.h in
// NVIDIA's NVAPI SDK (github.com/NVIDIA/nvapi), as the SDK's static library
// does. The structures here are nvapi.h's, which it packs to 8 bytes, as
// repr(C) lays them out on x64, and each says its size and version in its
// first field, as MAKE_NVAPI_VERSION makes it, which the driver checks.
//
// The DLL is loaded, and NVAPI initialized, once for the process, the first
// time that a Reflex is made, and kept: like GameInput's runtime, it's never
// unloaded, so that no Reflex ever outlives it.

use core::ffi::c_void;
use std::sync::OnceLock;

use windows_api_raw::{GetProcAddress, ID3D12Device, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows_core::{Interface, s, w};

// NvAPI_Status: NVAPI_OK, 0, or an error, below it.
type Status = i32;

const NVAPI_OK: Status = 0;

// The functions' IDs, from nvapi_interface.h.
const INITIALIZE: u32 = 0x0150_e828;
const GET_ERROR_MESSAGE: u32 = 0x6c2d_048c;
const D3D_SET_SLEEP_MODE: u32 = 0xac1c_a9e0;
const D3D_GET_SLEEP_STATUS: u32 = 0xaef9_6ca1;
const D3D_SLEEP: u32 = 0x852c_d1d2;
const D3D_SET_LATENCY_MARKER: u32 = 0xd998_4c05;

// MAKE_NVAPI_VERSION: the structure's size, with its version above it.
const fn version_of<T>(version: u32) -> u32 {
    size_of::<T>() as u32 | (version << 16)
}

// NV_SET_SLEEP_MODE_PARAMS_V1. NvBool is a byte.
#[repr(C)]
struct SetSleepModeParams {
    version: u32,
    low_latency_mode: u8,
    low_latency_boost: u8,
    minimum_interval_us: u32,
    use_markers_to_optimize: u8,
    reserved: [u8; 31],
}

// NV_GET_SLEEP_STATUS_PARAMS_V1.
#[repr(C)]
struct GetSleepStatusParams {
    version: u32,
    low_latency_mode: u8,
    reserved: [u8; 128],
}

// NV_LATENCY_MARKER_PARAMS_V1, whose NV_LATENCY_MARKER_TYPE is a C enum, 4
// bytes.
#[repr(C)]
struct LatencyMarkerParams {
    version: u32,
    frame_id: u64,
    marker_type: i32,
    reserved: [u8; 64],
}

// The sizes that nvapi.h's structures have on x64, which their versions say.
const _: () = assert!(size_of::<SetSleepModeParams>() == 44);
const _: () = assert!(size_of::<GetSleepStatusParams>() == 136);
const _: () = assert!(size_of::<LatencyMarkerParams>() == 88);

type QueryInterface = unsafe extern "C" fn(u32) -> *mut c_void;
type Initialize = unsafe extern "C" fn() -> Status;
// NvAPI_ShortString is 64 chars, which C passes as a pointer.
type GetErrorMessage = unsafe extern "C" fn(Status, *mut u8) -> Status;
// The Direct3D functions take the device as an IUnknown pointer, which is the
// device's own pointer: ID3D12Device derives from IUnknown alone.
type SetSleepMode = unsafe extern "C" fn(*mut c_void, *mut SetSleepModeParams) -> Status;
type GetSleepStatus = unsafe extern "C" fn(*mut c_void, *mut GetSleepStatusParams) -> Status;
type Sleep = unsafe extern "C" fn(*mut c_void) -> Status;
type SetLatencyMarker = unsafe extern "C" fn(*mut c_void, *mut LatencyMarkerParams) -> Status;

// NVAPI's functions that Reflex needs.
struct Api {
    // Names a status, like NVAPI_NOT_SUPPORTED, if the driver has it.
    get_error_message: Option<GetErrorMessage>,
    set_sleep_mode: SetSleepMode,
    get_sleep_status: GetSleepStatus,
    sleep: Sleep,
    set_latency_marker: SetLatencyMarker,
}

// NVAPI, loaded and initialized once for the process, or why it couldn't be.
fn api() -> Result<&'static Api, String> {
    static API: OnceLock<Result<Api, String>> = OnceLock::new();
    API.get_or_init(|| unsafe { load() }).as_ref().map_err(Clone::clone)
}

// Loads nvapi64.dll from System32 alone, never from beside the exe or the
// current folder, finds the functions, and initializes NVAPI.
unsafe fn load() -> Result<Api, String> {
    unsafe {
        let module = LoadLibraryExW(w!("nvapi64.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32 as u32);
        if module.0.is_null() {
            let error = windows_core::Error::from_thread();
            return Err(format!("Couldn't load nvapi64.dll, which NVIDIA's driver installs in System32: {}", error.message()));
        }
        let Some(query) = GetProcAddress(module, s!("nvapi_QueryInterface")) else {
            return Err("nvapi64.dll has no nvapi_QueryInterface.".to_string());
        };
        let query = std::mem::transmute::<unsafe extern "system" fn() -> isize, QueryInterface>(query);
        let find = |id: u32, name: &str| {
            let address = query(id);
            if address.is_null() { Err(format!("NVIDIA's driver has no {name}.")) } else { Ok(address) }
        };
        let get_error_message = find(GET_ERROR_MESSAGE, "NvAPI_GetErrorMessage")
            .ok()
            .map(|address| std::mem::transmute::<*mut c_void, GetErrorMessage>(address));
        let initialize = std::mem::transmute::<*mut c_void, Initialize>(find(INITIALIZE, "NvAPI_Initialize")?);
        let status = initialize();
        if status != NVAPI_OK {
            return Err(failure(get_error_message, "NvAPI_Initialize", status));
        }
        Ok(Api {
            get_error_message,
            set_sleep_mode: std::mem::transmute::<*mut c_void, SetSleepMode>(find(D3D_SET_SLEEP_MODE, "NvAPI_D3D_SetSleepMode")?),
            get_sleep_status: std::mem::transmute::<*mut c_void, GetSleepStatus>(find(D3D_GET_SLEEP_STATUS, "NvAPI_D3D_GetSleepStatus")?),
            sleep: std::mem::transmute::<*mut c_void, Sleep>(find(D3D_SLEEP, "NvAPI_D3D_Sleep")?),
            set_latency_marker: std::mem::transmute::<*mut c_void, SetLatencyMarker>(find(D3D_SET_LATENCY_MARKER, "NvAPI_D3D_SetLatencyMarker")?),
        })
    }
}

// What a function's failure says: the status's name, like NVAPI_NOT_SUPPORTED,
// if the driver can name it, and its number.
fn failure(get_error_message: Option<GetErrorMessage>, function: &str, status: Status) -> String {
    let mut text = [0u8; 64];
    let named = get_error_message.is_some_and(|get| unsafe { get(status, text.as_mut_ptr()) } == NVAPI_OK);
    let length = text.iter().position(|&byte| byte == 0).unwrap_or(text.len());
    let name = String::from_utf8_lossy(&text[..length]);
    if named && !name.is_empty() { format!("{function} failed: {name} ({status}).") } else { format!("{function} failed with NVAPI's status {status}.") }
}

// The shortest interval between frames, in whole microseconds, that keeps
// them to at most `rate` a second: 1 / `rate`, rounded up, so that it's never
// faster. 8,696 µs at 115 frames a second, 114.995. 0, no limit, if the rate
// isn't above 0.
pub fn minimum_interval_us(rate: f64) -> u32 {
    if !rate.is_finite() || rate <= 0.0 {
        return 0;
    }
    (1_000_000.0 / rate).ceil().min(u32::MAX as f64) as u32
}

// What Reflex does with a device's frames, which NvAPI_D3D_SetSleepMode sets,
// and which lasts until it's set again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SleepMode {
    // Whether the driver keeps the frames' latency low: it holds the thread
    // in Sleep until the frame can start late enough that it doesn't wait for
    // the GPU or the frame rate limit after its input.
    pub low_latency: bool,
    // Whether the GPU runs at its highest clocks, whatever its load, which
    // can lower the latency when the CPU limits the frames, for more power.
    pub boost: bool,
    // The shortest interval between frames, in microseconds, which Sleep
    // holds the thread to, or 0 for none.
    pub minimum_interval_us: u32,
    // Whether the driver may use the latency markers to optimize.
    pub use_markers_to_optimize: bool,
}

impl SleepMode {
    // Reflex off: no low latency, boost or limit. A device starts with it.
    pub const OFF: SleepMode = SleepMode {
        low_latency: false,
        boost: false,
        minimum_interval_us: 0,
        use_markers_to_optimize: false,
    };

    // Low latency, at most `rate` frames a second, without boost, or the
    // markers' optimizations.
    pub fn capped(rate: f64) -> SleepMode {
        SleepMode {
            low_latency: true,
            minimum_interval_us: minimum_interval_us(rate),
            ..SleepMode::OFF
        }
    }
}

// Where a frame is, for Reflex's latency markers, which NVAPI's
// NV_LATENCY_MARKER_TYPE numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marker {
    // The frame starts, after Sleep, before it reads its input: the frame's
    // first marker.
    SimulationStart = 0,
    // The frame has done what its input does.
    SimulationEnd = 1,
    // Before the frame's first Direct3D call.
    RenderSubmitStart = 2,
    // After its last, before Present.
    RenderSubmitEnd = 3,
    // Right before Present.
    PresentStart = 4,
    // Right after Present.
    PresentEnd = 5,
}

// Reflex for one Direct3D 12 device. Its functions are called on the thread
// that draws the frames.
pub struct Reflex {
    api: &'static Api,
    device: ID3D12Device,
}

impl Reflex {
    // Reflex for the device, once NVAPI is loaded and initialized, and the
    // driver says the device's sleep status, which it doesn't for a device
    // that isn't NVIDIA's, like WARP's. Says why if it can't.
    pub fn new(device: &ID3D12Device) -> Result<Reflex, String> {
        let reflex = Reflex { api: api()?, device: device.clone() };
        reflex.low_latency()?;
        Ok(reflex)
    }

    fn device(&self) -> *mut c_void {
        self.device.as_raw()
    }

    // Sets the device's sleep mode, which lasts until it's set again, so it's
    // set when it changes, not every frame.
    pub fn set_sleep_mode(&self, mode: SleepMode) -> Result<(), String> {
        let mut params = SetSleepModeParams {
            version: version_of::<SetSleepModeParams>(1),
            low_latency_mode: mode.low_latency as u8,
            low_latency_boost: mode.boost as u8,
            minimum_interval_us: mode.minimum_interval_us,
            use_markers_to_optimize: mode.use_markers_to_optimize as u8,
            reserved: [0; 31],
        };
        let status = unsafe { (self.api.set_sleep_mode)(self.device(), &mut params) };
        self.check("NvAPI_D3D_SetSleepMode", status)
    }

    // Whether the driver keeps the device's frames' latency low now, which
    // may not be what the sleep mode asked for, as the driver may not have
    // it, or the NVIDIA Control Panel may say otherwise.
    pub fn low_latency(&self) -> Result<bool, String> {
        let mut params = GetSleepStatusParams {
            version: version_of::<GetSleepStatusParams>(1),
            low_latency_mode: 0,
            reserved: [0; 128],
        };
        let status = unsafe { (self.api.get_sleep_status)(self.device(), &mut params) };
        self.check("NvAPI_D3D_GetSleepStatus", status)?;
        Ok(params.low_latency_mode != 0)
    }

    // Holds the thread until the next frame should start, as the sleep mode
    // has it: the frame's first call, before its input. Once a program calls
    // it, it must call it once every frame, or the driver holds the frames
    // elsewhere after a few: in Present.
    pub fn sleep(&self) -> Result<(), String> {
        let status = unsafe { (self.api.sleep)(self.device()) };
        self.check("NvAPI_D3D_Sleep", status)
    }

    // Says where the frame `frame` is. A frame's markers come in Marker's
    // order, from SimulationStart, after its Sleep, and frames' numbers only
    // ever go up.
    pub fn mark(&self, frame: u64, marker: Marker) -> Result<(), String> {
        let mut params = LatencyMarkerParams {
            version: version_of::<LatencyMarkerParams>(1),
            frame_id: frame,
            marker_type: marker as i32,
            reserved: [0; 64],
        };
        let status = unsafe { (self.api.set_latency_marker)(self.device(), &mut params) };
        self.check("NvAPI_D3D_SetLatencyMarker", status)
    }

    fn check(&self, function: &str, status: Status) -> Result<(), String> {
        if status == NVAPI_OK { Ok(()) } else { Err(failure(self.api.get_error_message, function, status)) }
    }
}
