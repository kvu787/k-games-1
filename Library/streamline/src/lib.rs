// NVIDIA Streamline, hooked by hand, for NVIDIA Reflex: a program upgrades its
// own DXGI factory and device to Streamline's proxies, and makes its swap chain
// and that chain's command queue with those. Every other call goes to the
// native objects.

mod signature;
pub mod sl;

use core::ffi::{c_char, c_void};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};

use windows_bindings_raw::*;
use windows_core::{Interface, PCSTR, PCWSTR};

// Absolute, as Streamline wants its plugins' folder.
pub fn bin_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("bin")
}

// sl.interposer.dll stays loaded: Streamline's proxies and frame tokens, which
// can outlive a session, need it.
struct Interposer {
    init: sl::Init,
    shutdown: sl::Shutdown,
    is_feature_supported: sl::IsFeatureSupported,
    get_feature_version: sl::GetFeatureVersion,
    set_d3d_device: sl::SetD3dDevice,
    upgrade_interface: sl::UpgradeInterface,
    get_native_interface: sl::GetNativeInterface,
    get_feature_function: sl::GetFeatureFunction,
    get_new_frame_token: sl::GetNewFrameToken,
}

static INTERPOSER: OnceLock<Result<Interposer, String>> = OnceLock::new();

type Farproc = unsafe extern "system" fn() -> isize;

fn load_interposer() -> Result<Interposer, String> {
    let path = bin_folder().join("sl.interposer.dll");
    signature::verify(&path)?;
    let wide = signature::wide_path(&path);
    // Only its own folder and System32, never the program's or the current one.
    let module = unsafe { LoadLibraryExW(PCWSTR(wide.as_ptr()), core::ptr::null_mut(), (LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32) as u32) };
    if module.is_null() {
        return Err(format!("Couldn't load {}: {}", path.display(), windows_core::Error::from_thread()));
    }
    let find = |name: &'static [u8]| -> Result<Farproc, String> {
        unsafe { GetProcAddress(module, PCSTR(name.as_ptr())) }.ok_or_else(|| {
            let name = String::from_utf8_lossy(&name[..name.len() - 1]);
            format!("{} has no {name}.", path.display())
        })
    };
    // Each export has the type that sl_core_api.h gives it.
    unsafe {
        Ok(Interposer {
            init: core::mem::transmute::<Farproc, sl::Init>(find(b"slInit\0")?),
            shutdown: core::mem::transmute::<Farproc, sl::Shutdown>(find(b"slShutdown\0")?),
            is_feature_supported: core::mem::transmute::<Farproc, sl::IsFeatureSupported>(find(b"slIsFeatureSupported\0")?),
            get_feature_version: core::mem::transmute::<Farproc, sl::GetFeatureVersion>(find(b"slGetFeatureVersion\0")?),
            set_d3d_device: core::mem::transmute::<Farproc, sl::SetD3dDevice>(find(b"slSetD3DDevice\0")?),
            upgrade_interface: core::mem::transmute::<Farproc, sl::UpgradeInterface>(find(b"slUpgradeInterface\0")?),
            get_native_interface: core::mem::transmute::<Farproc, sl::GetNativeInterface>(find(b"slGetNativeInterface\0")?),
            get_feature_function: core::mem::transmute::<Farproc, sl::GetFeatureFunction>(find(b"slGetFeatureFunction\0")?),
            get_new_frame_token: core::mem::transmute::<Farproc, sl::GetNewFrameToken>(find(b"slGetNewFrameToken\0")?),
        })
    }
}

fn interposer() -> Result<&'static Interposer, String> {
    INTERPOSER.get_or_init(load_interposer).as_ref().map_err(Clone::clone)
}

// Streamline has one session, with one device, for the whole process, so
// sessions take turns.
static IN_SESSION: Mutex<bool> = Mutex::new(false);
static SESSION_ENDED: Condvar = Condvar::new();

struct Turn;

impl Turn {
    fn take() -> Turn {
        let mut in_session = IN_SESSION.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        while *in_session {
            in_session = SESSION_ENDED.wait(in_session).unwrap_or_else(|poisoned| poisoned.into_inner());
        }
        *in_session = true;
        Turn
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        *IN_SESSION.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = false;
        SESSION_ENDED.notify_one();
    }
}

// The session that's on, from 1, or 0 between sessions. A session's end unloads
// the plugins that a Reflex's functions are in, so a Reflex checks this first.
static SESSION: AtomicU64 = AtomicU64::new(0);
static SESSIONS: AtomicU64 = AtomicU64::new(0);

static LAST_ERROR: Mutex<Option<String>> = Mutex::new(None);

unsafe extern "C" fn log(kind: u32, message: *const c_char) {
    if message.is_null() || (kind != sl::LOG_TYPE_WARN && kind != sl::LOG_TYPE_ERROR) {
        return;
    }
    let message = PCSTR(message as *const u8);
    let text = String::from_utf8_lossy(unsafe { message.as_bytes() }).trim_end().to_string();
    let _ = writeln!(std::io::stderr(), "Streamline: {text}");
    if kind == sl::LOG_TYPE_ERROR {
        *LAST_ERROR.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(text);
    }
}

fn failure(function: &str, status: sl::Status) -> String {
    let logged = LAST_ERROR.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take();
    match logged {
        Some(logged) => format!("{function} failed with {}: {logged}", sl::status_name(status)),
        None => format!("{function} failed with {}", sl::status_name(status)),
    }
}

fn check(function: &str, status: sl::Status) -> Result<(), String> {
    if status == sl::OK { Ok(()) } else { Err(failure(function, status)) }
}

const FEATURES: [u32; 2] = [sl::FEATURE_REFLEX, sl::FEATURE_PCL];

// A GUID of KGames' own, which NVIDIA asks for from custom engines.
const PROJECT_ID: &[u8] = b"01a27f80-3e12-756b-90da-ae46cdb4235e\0";
const ENGINE_VERSION: &[u8] = concat!(env!("CARGO_PKG_VERSION"), "\0").as_bytes();

// It must be dropped before the device, the swap chains and the DXGI factory.
pub struct Session {
    interposer: &'static Interposer,
    reflex: Option<Reflex>,
    _turn: Turn,
}

impl Session {
    // Must come before the program makes a swap chain. Waits for the process's
    // last session to end. Without eAllowOTA and eLoadDownloadedPlugins,
    // Streamline loads its plugins from bin_folder() only, so every run has the
    // same code.
    pub fn start() -> Result<Session, String> {
        let interposer = interposer()?;
        let turn = Turn::take();
        let folder: Vec<u16> = bin_folder().as_os_str().to_string_lossy().encode_utf16().chain(Some(0)).collect();
        let paths = [PCWSTR(folder.as_ptr())];
        let preferences = sl::Preferences {
            base: sl::Base::new(sl::PREFERENCES, 1),
            show_console: false,
            log_level: sl::LOG_LEVEL_DEFAULT,
            paths_to_plugins: paths.as_ptr(),
            num_paths_to_plugins: paths.len() as u32,
            path_to_logs_and_data: PCWSTR::null(),
            allocate_callback: core::ptr::null(),
            release_callback: core::ptr::null(),
            log_message_callback: Some(log),
            flags: sl::DISABLE_CL_STATE_TRACKING | sl::USE_MANUAL_HOOKING,
            features_to_load: FEATURES.as_ptr(),
            num_features_to_load: FEATURES.len() as u32,
            application_id: 0,
            engine: sl::ENGINE_CUSTOM,
            engine_version: PCSTR(ENGINE_VERSION.as_ptr()),
            project_id: PCSTR(PROJECT_ID.as_ptr()),
            render_api: sl::RENDER_API_D3D12,
        };
        LAST_ERROR.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take();
        check("slInit", unsafe { (interposer.init)(&preferences, sl::SDK_VERSION) })?;
        SESSION.store(SESSIONS.fetch_add(1, Ordering::Relaxed) + 1, Ordering::Release);
        Ok(Session {
            interposer,
            reflex: None,
            _turn: turn,
        })
    }

    // The error says why the adapter doesn't have the feature.
    pub fn supports(&self, feature: u32, adapter: LUID) -> Result<(), String> {
        let mut luid = adapter;
        let info = sl::AdapterInfo {
            base: sl::Base::new(sl::ADAPTER_INFO, 1),
            device_luid: &mut luid as *mut LUID as *mut u8,
            device_luid_size_in_bytes: size_of::<LUID>() as u32,
            vk_physical_device: core::ptr::null_mut(),
        };
        check("slIsFeatureSupported", unsafe { (self.interposer.is_feature_supported)(feature, &info) })
    }

    pub fn feature_version(&self, feature: u32) -> Result<sl::Version, String> {
        let mut version = sl::FeatureVersion {
            base: sl::Base::new(sl::FEATURE_VERSION, 1),
            version_sl: sl::Version::default(),
            version_ngx: sl::Version::default(),
        };
        check("slGetFeatureVersion", unsafe { (self.interposer.get_feature_version)(feature, &mut version) })?;
        Ok(version.version_sl)
    }

    // `device` is the program's own, not a proxy.
    pub fn set_d3d12_device(&mut self, device: &impl Interface, with_reflex: bool) -> Result<(), String> {
        check("slSetD3DDevice", unsafe { (self.interposer.set_d3d_device)(device.as_raw()) })?;
        if with_reflex {
            self.reflex = Some(self.find_reflex()?);
        }
        Ok(())
    }

    fn feature_function(&self, feature: u32, name: &'static [u8]) -> Result<Farproc, String> {
        let mut function: *mut c_void = core::ptr::null_mut();
        let shown = String::from_utf8_lossy(&name[..name.len() - 1]);
        check(&format!("slGetFeatureFunction({shown})"), unsafe { (self.interposer.get_feature_function)(feature, PCSTR(name.as_ptr()), &mut function) })?;
        if function.is_null() {
            return Err(format!("slGetFeatureFunction gave no {shown}."));
        }
        Ok(unsafe { core::mem::transmute::<*mut c_void, Farproc>(function) })
    }

    fn find_reflex(&self) -> Result<Reflex, String> {
        // Each function has the type that sl_reflex.h or sl_pcl.h gives it.
        unsafe {
            Ok(Reflex {
                get_state: core::mem::transmute::<Farproc, sl::ReflexGetState>(self.feature_function(sl::FEATURE_REFLEX, b"slReflexGetState\0")?),
                sleep: core::mem::transmute::<Farproc, sl::ReflexSleep>(self.feature_function(sl::FEATURE_REFLEX, b"slReflexSleep\0")?),
                set_options: core::mem::transmute::<Farproc, sl::ReflexSetOptions>(self.feature_function(sl::FEATURE_REFLEX, b"slReflexSetOptions\0")?),
                pcl_get_state: core::mem::transmute::<Farproc, sl::PclGetState>(self.feature_function(sl::FEATURE_PCL, b"slPCLGetState\0")?),
                set_marker: core::mem::transmute::<Farproc, sl::PclSetMarker>(self.feature_function(sl::FEATURE_PCL, b"slPCLSetMarker\0")?),
                get_new_frame_token: self.interposer.get_new_frame_token,
                session: SESSION.load(Ordering::Acquire),
            })
        }
    }

    pub fn reflex(&self) -> Option<&Reflex> {
        self.reflex.as_ref()
    }

    // Streamline's proxy for the program's own DXGI factory or device. What a
    // proxy makes, a swap chain or a command queue, is a proxy too.
    pub fn upgrade<T: Interface>(&self, native: &T) -> Result<T, String> {
        let mut raw = native.as_raw();
        check("slUpgradeInterface", unsafe { (self.interposer.upgrade_interface)(&mut raw) })?;
        if raw == native.as_raw() {
            return Ok(native.clone());
        }
        // The proxy starts with one reference, the caller's.
        let proxy = unsafe { windows_core::IUnknown::from_raw(raw) };
        proxy.cast::<T>().map_err(|error| format!("Streamline's proxy isn't a {}: {error}", core::any::type_name::<T>()))
    }

    // The object behind a proxy, for the calls that Streamline doesn't hook.
    pub fn native<T: Interface>(&self, proxy: &T) -> Result<T, String> {
        let mut base: *mut c_void = core::ptr::null_mut();
        check("slGetNativeInterface", unsafe { (self.interposer.get_native_interface)(proxy.as_raw(), &mut base) })?;
        if base.is_null() {
            return Err("slGetNativeInterface gave no native interface.".to_string());
        }
        // It holds a reference for the caller.
        let base = unsafe { windows_core::IUnknown::from_raw(base) };
        base.cast::<T>().map_err(|error| format!("The native interface isn't a {}: {error}", core::any::type_name::<T>()))
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.reflex = None;
        SESSION.store(0, Ordering::Release);
        if let Err(error) = check("slShutdown", unsafe { (self.interposer.shutdown)() }) {
            let _ = writeln!(std::io::stderr(), "{error}");
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Options {
    pub low_latency: bool,
    // Keeps the GPU's clocks up while it waits for the CPU, at the cost of
    // power.
    pub boost: bool,
    // The shortest time between frames, or 0 for no limit.
    pub frame_limit_us: u32,
    pub use_markers_to_optimize: bool,
}

impl Options {
    pub const OFF: Options = Options {
        low_latency: false,
        boost: false,
        frame_limit_us: 0,
        use_markers_to_optimize: false,
    };

    // `rate` is in frames a second. The markers' optimization is for programs
    // whose frames' CPU work swings a lot.
    pub fn capped(rate: f64, boost: bool) -> Options {
        Options {
            low_latency: true,
            boost,
            frame_limit_us: frame_limit_us(rate),
            use_markers_to_optimize: false,
        }
    }
}

// Rounded up, so that frames are never faster than the rate.
pub fn frame_limit_us(rate: f64) -> u32 {
    if rate.is_finite() && rate > 0.0 { (1_000_000.0 / rate).ceil().min(u32::MAX as f64) as u32 } else { 0 }
}

// sl::PCLMarker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Marker {
    SimulationStart = 0,
    SimulationEnd = 1,
    RenderSubmitStart = 2,
    RenderSubmitEnd = 3,
    PresentStart = 4,
    PresentEnd = 5,
    // The frame whose input the ping message arrived before.
    PcLatencyPing = 8,
}

// The token is in sl.interposer.dll, which stays loaded.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub index: u32,
    token: *const c_void,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub low_latency_available: bool,
    pub latency_report_available: bool,
}

// The driver's times for a frame, in performance counter ticks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub frame: u64,
    pub simulation_start: u64,
    pub simulation_end: u64,
    pub render_submit_start: u64,
    pub render_submit_end: u64,
    pub present_start: u64,
    pub present_end: u64,
    pub driver_start: u64,
    pub driver_end: u64,
    pub os_render_queue_start: u64,
    pub os_render_queue_end: u64,
    pub gpu_render_start: u64,
    pub gpu_render_end: u64,
    pub gpu_active_render_us: u32,
    pub gpu_frame_us: u32,
}

// Every call fails once the session has shut down.
#[derive(Clone)]
pub struct Reflex {
    get_state: sl::ReflexGetState,
    sleep: sl::ReflexSleep,
    set_options: sl::ReflexSetOptions,
    pcl_get_state: sl::PclGetState,
    set_marker: sl::PclSetMarker,
    get_new_frame_token: sl::GetNewFrameToken,
    session: u64,
}

impl Reflex {
    fn on(&self, function: &str) -> Result<(), String> {
        if SESSION.load(Ordering::Acquire) == self.session {
            Ok(())
        } else {
            Err(format!("{function} wasn't called: its Streamline session has shut down."))
        }
    }

    pub fn set_options(&self, options: Options) -> Result<(), String> {
        let options = sl::ReflexOptions {
            base: sl::Base::new(sl::REFLEX_OPTIONS, 1),
            mode: match (options.low_latency, options.boost) {
                (false, _) => sl::REFLEX_MODE_OFF,
                (true, false) => sl::REFLEX_MODE_LOW_LATENCY,
                (true, true) => sl::REFLEX_MODE_LOW_LATENCY_WITH_BOOST,
            },
            frame_limit_us: options.frame_limit_us,
            use_markers_to_optimize: options.use_markers_to_optimize,
            virtual_key: 0,
            id_thread: 0,
        };
        self.on("slReflexSetOptions")?;
        check("slReflexSetOptions", unsafe { (self.set_options)(&options) })
    }

    // The reports are of the last frames, oldest first.
    pub fn state_and_reports(&self) -> Result<(State, Vec<Report>), String> {
        self.on("slReflexGetState")?;
        let mut state = sl::ReflexState::new();
        check("slReflexGetState", unsafe { (self.get_state)(&mut *state) })?;
        let reports = if state.latency_report_available {
            state
                .frame_report
                .iter()
                .filter(|report| report.frame_id != 0)
                .map(|report| Report {
                    frame: report.frame_id,
                    simulation_start: report.sim_start_time,
                    simulation_end: report.sim_end_time,
                    render_submit_start: report.render_submit_start_time,
                    render_submit_end: report.render_submit_end_time,
                    present_start: report.present_start_time,
                    present_end: report.present_end_time,
                    driver_start: report.driver_start_time,
                    driver_end: report.driver_end_time,
                    os_render_queue_start: report.os_render_queue_start_time,
                    os_render_queue_end: report.os_render_queue_end_time,
                    gpu_render_start: report.gpu_render_start_time,
                    gpu_render_end: report.gpu_render_end_time,
                    gpu_active_render_us: report.gpu_active_render_time_us,
                    gpu_frame_us: report.gpu_frame_time_us,
                })
                .collect()
        } else {
            Vec::new()
        };
        Ok((
            State {
                low_latency_available: state.low_latency_available,
                latency_report_available: state.latency_report_available,
            },
            reports,
        ))
    }

    pub fn state(&self) -> Result<State, String> {
        self.state_and_reports().map(|(state, _)| state)
    }

    // The window message that PC Latency Stats posts to the foreground window
    // while a tool like PresentMon measures latency. The frame that starts
    // after it arrives sends Marker::PcLatencyPing.
    pub fn ping_message(&self) -> Result<u32, String> {
        let mut state = sl::PclState {
            base: sl::Base::new(sl::PCL_STATE, 1),
            stats_window_message: 0,
        };
        self.on("slPCLGetState")?;
        check("slPCLGetState", unsafe { (self.pcl_get_state)(&mut state) })?;
        Ok(state.stats_window_message)
    }

    pub fn frame(&self, index: u32) -> Result<Frame, String> {
        self.on("slGetNewFrameToken")?;
        let mut token: *const c_void = core::ptr::null();
        check("slGetNewFrameToken", unsafe { (self.get_new_frame_token)(&mut token, &index) })?;
        Ok(Frame { index, token })
    }

    // Call it before the frame reads input.
    pub fn sleep(&self, frame: Frame) -> Result<(), String> {
        self.on("slReflexSleep")?;
        check("slReflexSleep", unsafe { (self.sleep)(frame.token) })
    }

    pub fn mark(&self, frame: Frame, marker: Marker) -> Result<(), String> {
        self.on("slPCLSetMarker")?;
        check("slPCLSetMarker", unsafe { (self.set_marker)(marker as u32, frame.token) })
    }
}
