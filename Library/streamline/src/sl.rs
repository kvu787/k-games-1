// Streamline's C ABI, from the headers of NVIDIA's Streamline SDK 2.14.16
// (include/sl*.h, MIT): its structures, as repr(C) lays them out on x64, as
// MSVC does, and the functions that sl.interposer.dll exports, and that
// slGetFeatureFunction gives for Reflex and PCL. Its C++ references are
// pointers, and on x64 every function has the one calling convention.
//
// Every structure starts with sl::BaseStructure: a pointer to the next in a
// chain, the structure's type, a GUID, and its version, which Streamline
// checks, as each structure's constructor sets them in C++.

use core::ffi::{c_char, c_void};
use std::mem::offset_of;

use windows_core::{GUID, PCSTR, PCWSTR};

// sl::kSDKVersion: 2.14.16, with sl::kSDKVersionMagic below it, which slInit
// checks against the version of sl.interposer.dll.
pub const SDK_VERSION: u64 = (2 << 48) | (14 << 32) | (16 << 16) | 0xfedc;

// sl::Result, an int, eOk or an error. Streamline's names, for errors.
pub type Status = i32;
pub const OK: Status = 0;
const STATUS_NAMES: [&str; 40] = [
    "eOk",
    "eErrorIO",
    "eErrorDriverOutOfDate",
    "eErrorOSOutOfDate",
    "eErrorOSDisabledHWS",
    "eErrorDeviceNotCreated",
    "eErrorNoSupportedAdapterFound",
    "eErrorAdapterNotSupported",
    "eErrorNoPlugins",
    "eErrorVulkanAPI",
    "eErrorDXGIAPI",
    "eErrorD3DAPI",
    "eErrorNRDAPI",
    "eErrorNVAPI",
    "eErrorReflexAPI",
    "eErrorNGXFailed",
    "eErrorJSONParsing",
    "eErrorMissingProxy",
    "eErrorMissingResourceState",
    "eErrorInvalidIntegration",
    "eErrorMissingInputParameter",
    "eErrorNotInitialized",
    "eErrorComputeFailed",
    "eErrorInitNotCalled",
    "eErrorExceptionHandler",
    "eErrorInvalidParameter",
    "eErrorMissingConstants",
    "eErrorDuplicatedConstants",
    "eErrorMissingOrInvalidAPI",
    "eErrorCommonConstantsMissing",
    "eErrorUnsupportedInterface",
    "eErrorFeatureMissing",
    "eErrorFeatureNotSupported",
    "eErrorFeatureMissingHooks",
    "eErrorFeatureFailedToLoad",
    "eErrorFeatureWrongPriority",
    "eErrorFeatureMissingDependency",
    "eErrorFeatureManagerInvalidState",
    "eErrorInvalidState",
    "eWarnOutOfVRAM",
];

// A status's name, like eErrorNoPlugins, with its number.
pub fn status_name(status: Status) -> String {
    match usize::try_from(status).ok().and_then(|index| STATUS_NAMES.get(index)) {
        Some(name) => format!("{name} ({status})"),
        None => format!("status {status}"),
    }
}

// sl::Feature.
pub const FEATURE_REFLEX: u32 = 3;
pub const FEATURE_PCL: u32 = 4;

// sl::PreferenceFlags.
pub const DISABLE_CL_STATE_TRACKING: u64 = 1 << 0;
pub const USE_MANUAL_HOOKING: u64 = 1 << 2;

// sl::LogLevel::eDefault, and sl::LogType's warnings and errors.
pub const LOG_LEVEL_DEFAULT: u32 = 1;
pub const LOG_TYPE_WARN: u32 = 1;
pub const LOG_TYPE_ERROR: u32 = 2;

// sl::EngineType::eCustom and sl::RenderAPI::eD3D12.
pub const ENGINE_CUSTOM: u32 = 0;
pub const RENDER_API_D3D12: u32 = 1;

// sl::BaseStructure.
#[repr(C)]
pub struct Base {
    pub next: *mut c_void,
    pub struct_type: GUID,
    pub struct_version: usize,
}

impl Base {
    pub const fn new(struct_type: GUID, struct_version: usize) -> Base {
        Base {
            next: core::ptr::null_mut(),
            struct_type,
            struct_version,
        }
    }
}

// sl::PFun_LogMessageCallback.
pub type LogCallback = unsafe extern "C" fn(u32, *const c_char);

// sl::Preferences, version 1.
#[repr(C)]
pub struct Preferences {
    pub base: Base,
    pub show_console: bool,
    pub log_level: u32,
    pub paths_to_plugins: *const PCWSTR,
    pub num_paths_to_plugins: u32,
    pub path_to_logs_and_data: PCWSTR,
    pub allocate_callback: *const c_void,
    pub release_callback: *const c_void,
    pub log_message_callback: Option<LogCallback>,
    pub flags: u64,
    pub features_to_load: *const u32,
    pub num_features_to_load: u32,
    pub application_id: u32,
    pub engine: u32,
    pub engine_version: PCSTR,
    pub project_id: PCSTR,
    pub render_api: u32,
}

pub const PREFERENCES: GUID = GUID::from_values(0x1ca1_0965, 0xbf8e, 0x432b, [0x8d, 0xa1, 0x67, 0x16, 0xd8, 0x79, 0xfb, 0x14]);

// sl::AdapterInfo, version 1, which names an adapter by its LUID.
#[repr(C)]
pub struct AdapterInfo {
    pub base: Base,
    pub device_luid: *mut u8,
    pub device_luid_size_in_bytes: u32,
    pub vk_physical_device: *mut c_void,
}

pub const ADAPTER_INFO: GUID = GUID::from_values(0x0677_315f, 0xa746, 0x4492, [0x9f, 0x42, 0xcb, 0x61, 0x42, 0xc9, 0xc3, 0xd4]);

// sl::Version.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub build: u32,
}

// sl::FeatureVersion, version 1.
#[repr(C)]
pub struct FeatureVersion {
    pub base: Base,
    pub version_sl: Version,
    pub version_ngx: Version,
}

pub const FEATURE_VERSION: GUID = GUID::from_values(0x6d5b_51f0, 0x076b, 0x486d, [0x99, 0x95, 0x5a, 0x56, 0x10, 0x43, 0xf5, 0xc1]);

// sl::ReflexMode, a C enum.
pub const REFLEX_MODE_OFF: i32 = 0;
pub const REFLEX_MODE_LOW_LATENCY: i32 = 1;
pub const REFLEX_MODE_LOW_LATENCY_WITH_BOOST: i32 = 2;

// sl::ReflexOptions, version 1.
#[repr(C)]
pub struct ReflexOptions {
    pub base: Base,
    pub mode: i32,
    pub frame_limit_us: u32,
    pub use_markers_to_optimize: bool,
    pub virtual_key: u16,
    pub id_thread: u32,
}

pub const REFLEX_OPTIONS: GUID = GUID::from_values(0xf03a_f81a, 0x6d0b, 0x4902, [0xa6, 0x51, 0xc4, 0x96, 0x5e, 0x21, 0x54, 0x34]);

// sl::ReflexReport, version 1: the driver's times for one frame, from its
// markers, in performance counter ticks, and the GPU's in microseconds.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ReflexReport {
    pub base_next: *mut c_void,
    pub base_struct_type: GUID,
    pub base_struct_version: usize,
    pub frame_id: u64,
    pub input_sample_time: u64,
    pub sim_start_time: u64,
    pub sim_end_time: u64,
    pub render_submit_start_time: u64,
    pub render_submit_end_time: u64,
    pub present_start_time: u64,
    pub present_end_time: u64,
    pub driver_start_time: u64,
    pub driver_end_time: u64,
    pub os_render_queue_start_time: u64,
    pub os_render_queue_end_time: u64,
    pub gpu_render_start_time: u64,
    pub gpu_render_end_time: u64,
    pub gpu_active_render_time_us: u32,
    pub gpu_frame_time_us: u32,
}

pub const REFLEX_REPORT: GUID = GUID::from_values(0x0d56_9b37, 0xa1c8, 0x4453, [0xbe, 0x4d, 0x40, 0xf4, 0xde, 0x57, 0x95, 0x2b]);

// sl::ReflexReport2, version 1.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ReflexReport2 {
    pub base_next: *mut c_void,
    pub base_struct_type: GUID,
    pub base_struct_version: usize,
    pub camera_constructed_time: u64,
    pub cross_adapter_copy_time_us: u32,
}

pub const REFLEX_REPORT_2: GUID = GUID::from_values(0x68bb_0632, 0x5e1c, 0x402b, [0x89, 0x9d, 0xb4, 0x9f, 0x63, 0x3c, 0x56, 0xc2]);

pub const REFLEX_FRAME_REPORT_COUNT: usize = 64;

// sl::ReflexState, version 2.
#[repr(C)]
pub struct ReflexState {
    pub base: Base,
    pub low_latency_available: bool,
    pub latency_report_available: bool,
    pub stats_window_message: u32,
    pub frame_report: [ReflexReport; REFLEX_FRAME_REPORT_COUNT],
    pub flash_indicator_driver_controlled: bool,
    pub frame_report_2: [ReflexReport2; REFLEX_FRAME_REPORT_COUNT],
}

pub const REFLEX_STATE: GUID = GUID::from_values(0xf0bb_5985, 0xdaf9, 0x4728, [0xb2, 0xfd, 0xae, 0x80, 0xa2, 0xbd, 0x79, 0x89]);

impl ReflexState {
    // As C++'s constructors make it, each report too.
    pub fn new() -> Box<ReflexState> {
        let report = ReflexReport {
            base_next: core::ptr::null_mut(),
            base_struct_type: REFLEX_REPORT,
            base_struct_version: 1,
            frame_id: 0,
            input_sample_time: 0,
            sim_start_time: 0,
            sim_end_time: 0,
            render_submit_start_time: 0,
            render_submit_end_time: 0,
            present_start_time: 0,
            present_end_time: 0,
            driver_start_time: 0,
            driver_end_time: 0,
            os_render_queue_start_time: 0,
            os_render_queue_end_time: 0,
            gpu_render_start_time: 0,
            gpu_render_end_time: 0,
            gpu_active_render_time_us: 0,
            gpu_frame_time_us: 0,
        };
        let report_2 = ReflexReport2 {
            base_next: core::ptr::null_mut(),
            base_struct_type: REFLEX_REPORT_2,
            base_struct_version: 1,
            camera_constructed_time: 0,
            cross_adapter_copy_time_us: 0,
        };
        Box::new(ReflexState {
            base: Base::new(REFLEX_STATE, 2),
            low_latency_available: false,
            latency_report_available: false,
            stats_window_message: 0,
            frame_report: [report; REFLEX_FRAME_REPORT_COUNT],
            flash_indicator_driver_controlled: false,
            frame_report_2: [report_2; REFLEX_FRAME_REPORT_COUNT],
        })
    }
}

// sl::PCLState, version 1.
#[repr(C)]
pub struct PclState {
    pub base: Base,
    pub stats_window_message: u32,
}

pub const PCL_STATE: GUID = GUID::from_values(0xcfa3_2f9b, 0x023c, 0x420e, [0x90, 0x56, 0x68, 0x32, 0xb7, 0x4f, 0x89, 0xb5]);

// The layouts that the headers' static_asserts and MSVC give on x64.
const _: () = assert!(size_of::<Base>() == 32);
const _: () = assert!(offset_of!(Preferences, render_api) == 136);
const _: () = assert!(size_of::<Preferences>() == 144);
const _: () = assert!(offset_of!(AdapterInfo, vk_physical_device) == 48);
const _: () = assert!(size_of::<FeatureVersion>() == 56);
const _: () = assert!(offset_of!(ReflexOptions, frame_limit_us) == 36);
const _: () = assert!(offset_of!(ReflexOptions, use_markers_to_optimize) == 40);
const _: () = assert!(offset_of!(ReflexOptions, virtual_key) == 42);
const _: () = assert!(size_of::<ReflexOptions>() == 48);
const _: () = assert!(size_of::<ReflexReport>() == 152);
const _: () = assert!(size_of::<ReflexReport2>() == 48);
const _: () = assert!(offset_of!(ReflexState, stats_window_message) == 36);
const _: () = assert!(offset_of!(ReflexState, frame_report) == 40);
const _: () = assert!(offset_of!(ReflexState, flash_indicator_driver_controlled) == 9768);
const _: () = assert!(offset_of!(ReflexState, frame_report_2) == 9776);
const _: () = assert!(size_of::<ReflexState>() == 12848);
const _: () = assert!(size_of::<PclState>() == 40);

// sl.interposer.dll's exports, from sl_core_api.h.
pub type Init = unsafe extern "C" fn(*const Preferences, u64) -> Status;
pub type Shutdown = unsafe extern "C" fn() -> Status;
pub type IsFeatureSupported = unsafe extern "C" fn(u32, *const AdapterInfo) -> Status;
pub type GetFeatureVersion = unsafe extern "C" fn(u32, *mut FeatureVersion) -> Status;
pub type SetD3dDevice = unsafe extern "C" fn(*mut c_void) -> Status;
pub type UpgradeInterface = unsafe extern "C" fn(*mut *mut c_void) -> Status;
pub type GetNativeInterface = unsafe extern "C" fn(*mut c_void, *mut *mut c_void) -> Status;
pub type GetFeatureFunction = unsafe extern "C" fn(u32, PCSTR, *mut *mut c_void) -> Status;
// sl::FrameToken is a C++ object that Streamline keeps, which the functions
// that take one take by reference.
pub type GetNewFrameToken = unsafe extern "C" fn(*mut *const c_void, *const u32) -> Status;

// Reflex's functions, from sl_reflex.h, and PCL's, from sl_pcl.h.
pub type ReflexGetState = unsafe extern "C" fn(*mut ReflexState) -> Status;
pub type ReflexSleep = unsafe extern "C" fn(*const c_void) -> Status;
pub type ReflexSetOptions = unsafe extern "C" fn(*const ReflexOptions) -> Status;
pub type PclGetState = unsafe extern "C" fn(*mut PclState) -> Status;
pub type PclSetMarker = unsafe extern "C" fn(u32, *const c_void) -> Status;
