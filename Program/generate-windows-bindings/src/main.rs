//! Generates `Library/windows-bindings-raw/src/bindings.rs`, which is checked in.
//!
//! To bind more of the Windows API, add names to the filters below and run this again:
//!
//! ```powershell
//! cargo run -p generate-windows-bindings
//! ```
//!
//! Bindgen pulls in the types that a signature mentions, but these must be listed explicitly:
//!
//! - Enums, to get their values. Otherwise, you only get an `i32` alias for the enum type.
//! - Interfaces, to call their methods. An interface name brings in all of its own methods, and
//!   `IDXGISwapChain::{GetBuffer, Present}` brings in only those.
//! - Parent interfaces, to call the methods they declare. For example, `Present` can't be called on
//!   an `IDXGISwapChain3` unless it's listed for `IDXGISwapChain`.
//!
//! GameInput isn't in the Windows metadata, so `Program/generate-gameinput-bindings` binds it.

const WINDOW: &[&str] = &[
    // Functions
    "CreateWindowExW",
    "DefWindowProcW",
    "DispatchMessageW",
    "GetClientRect",
    "GetDpiForWindow",
    "GetModuleHandleW",
    "GetMonitorInfoW",
    "GetWindowLongPtrW",
    "LoadCursorW",
    "MonitorFromWindow",
    "PeekMessageW",
    "RegisterClassExW",
    "SetProcessDpiAwarenessContext",
    "SetThreadDpiAwarenessContext",
    "SetWindowLongPtrW",
    "SetWindowPos",
    "SetWindowTextW",
    "WaitMessage",
    // Constants
    "DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2",
    "GWL_STYLE",
    "IDC_ARROW",
    "MONITOR_DEFAULTTONEAREST",
    "PM_REMOVE",
    "SWP_NOACTIVATE",
    "SWP_NOOWNERZORDER",
    "SW_SHOWNA",
    "USER_DEFAULT_SCREEN_DPI",
    "WM_DISPLAYCHANGE",
    "WM_DPICHANGED",
    "WM_MOVE",
    "WM_QUIT",
    "WM_SETTINGCHANGE",
    "WM_SIZE",
    "WM_SYSCHAR",
    "WM_SYSKEYDOWN",
    "WM_SYSKEYUP",
    "WS_MINIMIZE",
    "WS_POPUP",
    // Structs
    "MONITORINFO",
    "RECT",
];

/// Finding the displays and identifying them.
const DISPLAYS: &[&str] = &[
    // Functions
    "DisplayConfigGetDeviceInfo",
    "EnumDisplayMonitors",
    "GetDisplayConfigBufferSizes",
    "GetDpiForMonitor",
    "QueryDisplayConfig",
    // Enums
    "DISPLAYCONFIG_DEVICE_INFO_TYPE",
    "DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY",
    "MONITOR_DPI_TYPE",
    // Constants
    "E_FAIL",
    "E_INVALIDARG",
    "ERROR_INSUFFICIENT_BUFFER",
    "ERROR_SUCCESS",
    "MONITORINFOF_PRIMARY",
    "QDC_ONLY_ACTIVE_PATHS",
    // Structs
    "DISPLAYCONFIG_SOURCE_DEVICE_NAME",
    "DISPLAYCONFIG_TARGET_DEVICE_NAME",
    "MONITORINFOEXW",
];

/// Showing windows.
const SHOWING_WINDOWS: &[&str] = &[
    // Functions
    "ShowWindow",
    // Constants
    "GWLP_USERDATA",
    "SW_SHOW",
    "WM_PAINT",
];

/// Input, which comes from GameInput: Windows' cursor, which is hidden and kept inside the window
/// while it's the foreground window and has focus, at once if a click on the window gave it focus,
/// and otherwise once Windows' mouse buttons are let go of, with the pointer placed where it is,
/// and let go of only by the window that keeps it, within the screens, which Windows keeps a
/// confinement to, and the virtual key of a key that GameInput reads without one.
const INPUT: &[&str] = &[
    // Functions
    "ClientToScreen",
    "ClipCursor",
    "GetAsyncKeyState",
    "GetClipCursor",
    "GetCursorPos",
    "GetForegroundWindow",
    "GetSystemMetrics",
    "IsIconic",
    "SetCursorPos",
    // Constants
    "HTCLIENT",
    "MAPVK_VSC_TO_VK_EX",
    "SM_CXVIRTUALSCREEN",
    "SM_CYVIRTUALSCREEN",
    "SM_XVIRTUALSCREEN",
    "SM_YVIRTUALSCREEN",
    "VK_LBUTTON",
    "VK_MBUTTON",
    "VK_RBUTTON",
    "VK_XBUTTON1",
    "VK_XBUTTON2",
    "WHEEL_DELTA",
    "WM_MOUSEACTIVATE",
];

/// The performance counter, which input, frames and the display's flips are timed on.
const PERFORMANCE_COUNTER: &[&str] = &["QueryPerformanceCounter", "QueryPerformanceFrequency"];

/// `Library/scan-line`: which line of a display the scanout is on, and whether it's in the vertical
/// blank, which the refreshes' times come from, read on a thread that Windows runs before others.
const SCAN_LINE: &[&str] = &[
    // Functions
    "D3DKMTCloseAdapter",
    "D3DKMTGetScanLine",
    "D3DKMTOpenAdapterFromGdiDisplayName",
    "GetCurrentThread",
    "SetThreadPriority",
    // Constants
    "THREAD_PRIORITY_TIME_CRITICAL",
];

/// `Library/gui-2`: the console of the process that started a program, like cargo's, which a
/// program that can't start says why in.
const CONSOLE: &[&str] = &["AttachConsole", "ATTACH_PARENT_PROCESS"];

/// Waiting for messages and the swap chain together, as the main loops do.
const WAITING_FOR_MESSAGES: &[&str] = &["MsgWaitForMultipleObjects", "QS_ALLINPUT"];

/// Key names for the keyboard panel, and scan codes for scripted keys.
const KEY_NAMES: &[&str] = &["GetKeyNameTextW", "MapVirtualKeyW", "MAPVK_VK_TO_VSC_EX"];

/// Opting out of power throttling.
const POWER_THROTTLING: &[&str] = &[
    // Functions
    "GetCurrentProcess",
    "SetProcessInformation",
    // Constants
    "PROCESS_POWER_THROTTLING_CURRENT_VERSION",
    "PROCESS_POWER_THROTTLING_EXECUTION_SPEED",
    "ProcessPowerThrottling",
    // Structs
    "PROCESS_POWER_THROTTLING_STATE",
];

const SYNCHRONIZATION: &[&str] = &[
    // Functions
    "CloseHandle",
    "CreateEventW",
    "WaitForSingleObject",
    // Constants
    "INFINITE",
    "WAIT_OBJECT_0",
];

/// Finding the DLL that holds an address, like the GameInput runtime that `GameInput.lib`'s loader
/// loaded.
const MODULES: &[&str] = &[
    // Functions
    "GetModuleFileNameW",
    "GetModuleHandleExW",
    // Constants
    "GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS",
    "GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT",
];

/// `Library/streamline`: loading NVIDIA Streamline's `sl.interposer.dll` from its folder, or
/// System32, and finding its functions, once its signatures check out, as NVIDIA asks: Windows'
/// check of its Authenticode signature, and the public key of NVIDIA's own signature nested in it.
const STREAMLINE: &[&str] = &[
    // Functions
    "CertCloseStore",
    "CertFindCertificateInStore",
    "CertFreeCertificateContext",
    "CertOpenStore",
    "CryptDecodeObjectEx",
    "CryptMsgClose",
    "CryptMsgGetParam",
    "CryptMsgOpenToDecode",
    "CryptMsgUpdate",
    "CryptQueryObject",
    "GetProcAddress",
    "LoadLibraryExW",
    "LocalFree",
    "WinVerifyTrust",
    // Constants
    "CERT_CLOSE_STORE_FORCE_FLAG",
    "CERT_FIND_SUBJECT_CERT",
    "CERT_QUERY_CONTENT_FLAG_PKCS7_SIGNED_EMBED",
    "CERT_QUERY_FORMAT_FLAG_BINARY",
    "CERT_QUERY_OBJECT_FILE",
    "CERT_STORE_PROV_PKCS7",
    "CERT_STRONG_SIGN_OID_INFO_CHOICE",
    "CMSG_SIGNER_INFO_PARAM",
    "CNG_RSA_PUBLIC_KEY_BLOB",
    "CRYPT_DECODE_ALLOC_FLAG",
    "LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR",
    "LOAD_LIBRARY_SEARCH_SYSTEM32",
    "PKCS_7_ASN_ENCODING",
    "WSS_GET_SECONDARY_SIG_COUNT",
    "WSS_VERIFY_SPECIFIC",
    "WTD_CHOICE_FILE",
    "WTD_REVOKE_NONE",
    "WTD_STATEACTION_CLOSE",
    "WTD_STATEACTION_VERIFY",
    "WTD_UI_NONE",
    "X509_ASN_ENCODING",
    // Structs
    "CERT_STRONG_SIGN_PARA",
    "CMSG_SIGNER_INFO",
    "WINTRUST_DATA",
    "WINTRUST_FILE_INFO",
    "WINTRUST_SIGNATURE_SETTINGS",
];

/// Encoding PNGs with the Windows Imaging Component.
const IMAGING: &[&str] = &[
    // Functions
    "CoCreateInstance",
    "CoInitializeEx",
    // Interfaces
    "IWICBitmapEncoder::{Commit, CreateNewFrame, Initialize}",
    "IWICBitmapFrameEncode::{Commit, Initialize, SetPixelFormat, SetSize, WritePixels}",
    "IWICImagingFactory::{CreateEncoder, CreateStream}",
    "IWICStream::InitializeFromFilename",
    // Enums
    "CLSCTX",
    "COINIT",
    "WICBitmapEncoderCacheOption",
    // Constants
    "CLSID_WICImagingFactory",
    "GENERIC_WRITE",
    "GUID_ContainerFormatPng",
    "GUID_WICPixelFormat24bppBGR",
];

/// The font atlas, rasterized with DirectWrite, and `Library/gui-1`'s text layout.
const DIRECTWRITE: &[&str] = &[
    // Functions
    "DWriteCreateFactory",
    // Interfaces
    "IDWriteFactory::{CreateTextFormat, CreateTextLayout, GetSystemFontCollection}",
    "IDWriteFactory2::CreateGlyphRunAnalysis",
    "IDWriteFont::CreateFontFace",
    "IDWriteFontCollection::{FindFamilyName, GetFontFamily}",
    "IDWriteFontFace::GetMetrics",
    "IDWriteFontFace2::GetRecommendedRenderingMode",
    "IDWriteFontFamily::GetFirstMatchingFont",
    "IDWriteGlyphRunAnalysis::{CreateAlphaTexture, GetAlphaTextureBounds}",
    "IDWritePixelSnapping",
    "IDWriteTextFormat::{SetLineSpacing, SetWordWrapping}",
    "IDWriteTextLayout::{Draw, GetMetrics, HitTestPoint, HitTestTextPosition}",
    "IDWriteTextRenderer",
    // Enums
    "DWRITE_FACTORY_TYPE",
    "DWRITE_FONT_STRETCH",
    "DWRITE_FONT_STYLE",
    "DWRITE_FONT_WEIGHT",
    "DWRITE_GRID_FIT_MODE",
    "DWRITE_LINE_SPACING_METHOD",
    "DWRITE_MEASURING_MODE",
    "DWRITE_OUTLINE_THRESHOLD",
    "DWRITE_PARAGRAPH_ALIGNMENT",
    "DWRITE_RENDERING_MODE",
    "DWRITE_TEXT_ALIGNMENT",
    "DWRITE_TEXT_ANTIALIAS_MODE",
    "DWRITE_TEXTURE_TYPE",
    "DWRITE_WORD_WRAPPING",
    // Structs
    "DWRITE_FONT_METRICS",
    "DWRITE_GLYPH_RUN_DESCRIPTION",
    "DWRITE_HIT_TEST_METRICS",
    "DWRITE_LINE_METRICS",
    "DWRITE_TEXT_METRICS",
];

const DXGI: &[&str] = &[
    // Functions
    "CreateDXGIFactory2",
    // Interfaces
    "IDXGIAdapter::EnumOutputs",
    "IDXGIAdapter1::GetDesc1",
    "IDXGIAdapter3::QueryVideoMemoryInfo",
    "IDXGIFactory::MakeWindowAssociation",
    "IDXGIFactory2::CreateSwapChainForHwnd",
    "IDXGIFactory4::EnumWarpAdapter",
    "IDXGIFactory5::CheckFeatureSupport",
    "IDXGIFactory6",
    "IDXGIOutput::GetDesc",
    "IDXGISwapChain::{GetBuffer, Present, ResizeBuffers}",
    "IDXGISwapChain2::{GetFrameLatencyWaitableObject, SetMaximumFrameLatency}",
    "IDXGISwapChain3::GetCurrentBackBufferIndex",
    // Enums
    "DXGI_FEATURE",
    "DXGI_FORMAT",
    "DXGI_GPU_PREFERENCE",
    "DXGI_MEMORY_SEGMENT_GROUP",
    "DXGI_SWAP_CHAIN_FLAG",
    "DXGI_SWAP_EFFECT",
    // Constants
    "DXGI_CREATE_FACTORY_DEBUG",
    "DXGI_MWA_NO_ALT_ENTER",
    "DXGI_MWA_NO_WINDOW_CHANGES",
    "DXGI_PRESENT_ALLOW_TEARING",
    "DXGI_USAGE_RENDER_TARGET_OUTPUT",
];

const D3D12: &[&str] = &[
    // Functions
    "D3D12CreateDevice",
    "D3D12GetDebugInterface",
    // Interfaces
    "ID3D12CommandAllocator",
    "ID3D12CommandList",
    "ID3D12CommandQueue",
    "ID3D12Debug",
    "ID3D12DescriptorHeap",
    "ID3D12Device",
    "ID3D12Fence",
    "ID3D12GraphicsCommandList",
    "ID3D12InfoQueue::{ClearStoredMessages, GetMessage, GetNumStoredMessagesAllowedByRetrievalFilter}",
    "ID3D12PipelineState",
    "ID3D12QueryHeap",
    "ID3D12Resource",
    "ID3D12RootSignature",
    // Enums
    "D3D_FEATURE_LEVEL",
    "D3D_PRIMITIVE_TOPOLOGY",
    "D3D12_BLEND",
    "D3D12_BLEND_OP",
    "D3D12_CLEAR_FLAGS",
    "D3D12_COLOR_WRITE_ENABLE",
    "D3D12_COMMAND_LIST_TYPE",
    "D3D12_COMPARISON_FUNC",
    "D3D12_CULL_MODE",
    "D3D12_DEPTH_WRITE_MASK",
    "D3D12_DESCRIPTOR_HEAP_FLAGS",
    "D3D12_DESCRIPTOR_HEAP_TYPE",
    "D3D12_DSV_DIMENSION",
    "D3D12_DSV_FLAGS",
    "D3D12_FENCE_FLAGS",
    "D3D12_FILL_MODE",
    "D3D12_FILTER",
    "D3D12_HEAP_FLAGS",
    "D3D12_HEAP_TYPE",
    "D3D12_INPUT_CLASSIFICATION",
    "D3D12_MESSAGE_SEVERITY",
    "D3D12_PRIMITIVE_TOPOLOGY_TYPE",
    "D3D12_QUERY_HEAP_TYPE",
    "D3D12_QUERY_TYPE",
    "D3D12_RESOURCE_BARRIER_FLAGS",
    "D3D12_RESOURCE_BARRIER_TYPE",
    "D3D12_RESOURCE_DIMENSION",
    "D3D12_RESOURCE_FLAGS",
    "D3D12_RESOURCE_STATES",
    "D3D12_ROOT_SIGNATURE_FLAGS",
    "D3D12_RTV_DIMENSION",
    "D3D12_SRV_DIMENSION",
    "D3D12_TEXTURE_ADDRESS_MODE",
    "D3D12_TEXTURE_COPY_TYPE",
    "D3D12_TEXTURE_LAYOUT",
    // Constants
    "D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING",
    "D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES",
    "D3D12_TEXTURE_DATA_PITCH_ALIGNMENT",
];

/// Describing an input device from Windows' device tree.
const DEVICE_TREE: &[&str] = &[
    // Functions
    "CM_Get_Device_Interface_PropertyW",
    "CM_Get_DevNode_PropertyW",
    "CM_Get_Parent",
    "CM_Locate_DevNodeW",
    // Constants
    "CM_LOCATE_DEVNODE_NORMAL",
    "CR_BUFFER_SMALL",
    "CR_SUCCESS",
    "DEVPKEY_Device_BusReportedDeviceDesc",
    "DEVPKEY_Device_Class",
    "DEVPKEY_Device_DeviceDesc",
    "DEVPKEY_Device_DriverInfPath",
    "DEVPKEY_Device_FriendlyName",
    "DEVPKEY_Device_HardwareIds",
    "DEVPKEY_Device_InstanceId",
    "DEVPKEY_Device_LocationInfo",
    "DEVPKEY_Device_Manufacturer",
    "DEVPKEY_Device_Service",
    "DEVPROP_TYPE_STRING",
    "DEVPROP_TYPE_STRING_LIST",
];

/// `Library/gui-1`: its window, its input and its cursors.
const GUI_1: &[&str] = &[
    // Functions
    "DestroyWindow",
    "SetCursor",
    // Constants
    "WM_CLOSE",
    "WM_ERASEBKGND",
    "WM_SETCURSOR",
    "WS_EX_APPWINDOW",
];

/// Windows' cursors in the shapes of the interface's pointer, which Windows' cursor takes over the
/// window while `Ctrl+Shift+Alt+F11` shows it instead of the pointer that the interface draws.
const CURSORS: &[&str] = &[
    "IDC_CROSS",
    "IDC_HAND",
    "IDC_IBEAM",
    "IDC_NO",
    "IDC_SIZEALL",
    "IDC_SIZENESW",
    "IDC_SIZENS",
    "IDC_SIZENWSE",
    "IDC_SIZEWE",
];

/// Windows that test runs open beneath the others, and that a click never activates.
const BACKGROUND_WINDOWS: &[&str] = &[
    "GWL_EXSTYLE",
    "HWND_BOTTOM",
    "SWP_NOMOVE",
    "SWP_NOSIZE",
    "WS_EX_NOACTIVATE",
];

/// `Library/graphics`: the process's GPU scheduling priority, which coding agents' runs lower, so
/// that a game the user is playing keeps its frames.
const GPU_PRIORITY: &[&str] = &[
    // Functions
    "D3DKMTGetProcessSchedulingPriorityClass",
    "D3DKMTSetProcessSchedulingPriorityClass",
    // Enums
    "D3DKMT_SCHEDULINGPRIORITYCLASS",
];

/// `Library/present-timing`: a real-time ETW session that reads Windows' events about presents, and
/// TDH, which finds the fields in the events' payloads. Sessions are named after the program and
/// its process, and a leftover session of a process that's gone is stopped, so `OpenProcess` and
/// `GetExitCodeProcess` tell whether it's gone.
const PRESENT_TIMING: &[&str] = &[
    // Functions
    "CloseTrace",
    "ControlTraceW",
    "EnableTraceEx2",
    "GetCurrentProcessId",
    "GetExitCodeProcess",
    "OpenProcess",
    "OpenTraceW",
    "ProcessTrace",
    "QueryAllTracesW",
    "StartTraceW",
    "TdhGetEventInformation",
    // Enums
    "_TDH_IN_TYPE",
    "PROPERTY_FLAGS",
    // Constants
    "ENABLE_TRACE_PARAMETERS_VERSION_2",
    "ERROR_ACCESS_DENIED",
    "ERROR_ALREADY_EXISTS",
    "ERROR_MORE_DATA",
    "EVENT_CONTROL_CODE_DISABLE_PROVIDER",
    "EVENT_CONTROL_CODE_ENABLE_PROVIDER",
    "EVENT_ENABLE_PROPERTY_IGNORE_KEYWORD_0",
    "EVENT_FILTER_EVENT_ID",
    "EVENT_FILTER_TYPE_EVENT_ID",
    "EVENT_HEADER_FLAG_64_BIT_HEADER",
    "EVENT_TRACE_CONTROL_FLUSH",
    "EVENT_TRACE_CONTROL_STOP",
    "EVENT_TRACE_INDEPENDENT_SESSION_MODE",
    "EVENT_TRACE_REAL_TIME_MODE",
    "PROCESS_QUERY_LIMITED_INFORMATION",
    "PROCESS_TRACE_MODE_EVENT_RECORD",
    "PROCESS_TRACE_MODE_RAW_TIMESTAMP",
    "PROCESS_TRACE_MODE_REAL_TIME",
    "STILL_ACTIVE",
    "WNODE_FLAG_TRACED_GUID",
    // Structs
    "ENABLE_TRACE_PARAMETERS",
    "EVENT_FILTER_DESCRIPTOR",
    "EVENT_RECORD",
    "EVENT_TRACE_LOGFILEW",
    "EVENT_TRACE_PROPERTIES",
    "TRACE_EVENT_INFO",
];

/// `Program/frame-times`: finding a process by its exe's name or its ID, in a snapshot of the
/// system's processes.
const PROCESSES: &[&str] = &[
    // Functions
    "CreateToolhelp32Snapshot",
    "Process32FirstW",
    "Process32NextW",
    // Constants
    "TH32CS_SNAPPROCESS",
    // Structs
    "PROCESSENTRY32W",
];

/// `Test/game-input`: which DLLs the process has loaded, in a snapshot of its modules.
const LOADED_MODULES: &[&str] = &[
    // Functions
    "Module32FirstW",
    "Module32NextW",
    // Constants
    "TH32CS_SNAPMODULE",
    // Structs
    "MODULEENTRY32W",
];

/// Memory usage: how much GPU memory the process has reserved, for `Library/graphics`, and its
/// working set and private commit, for `Program/benchmarks`.
const MEMORY_USAGE: &[&str] = &["GetProcessMemoryInfo", "PROCESS_MEMORY_COUNTERS_EX"];

/// A window's background before its first frame: `Library/gui-1` fills it with GDI when Windows
/// asks the window to paint, which shows until the first present of the window's flip-model swap
/// chain, and `Test/gui-1` has the window print it into a bitmap to check it.
const WINDOW_BACKGROUND: &[&str] = &[
    // Functions
    "BeginPaint",
    "CreateCompatibleBitmap",
    "CreateCompatibleDC",
    "DeleteDC",
    "DeleteObject",
    "EndPaint",
    "FillRect",
    "GetDC",
    "GetPixel",
    "GetStockObject",
    "MonitorFromPoint",
    "ReleaseDC",
    "SelectObject",
    "SendMessageW",
    "SetDCBrushColor",
    "UpdateWindow",
    // Constants
    "DC_BRUSH",
    "MONITOR_DEFAULTTOPRIMARY",
    "PRF_CLIENT",
    "PRF_ERASEBKGND",
    "WM_PRINT",
];

/// `Test/gui-2`: NVIDIA PC Latency Stats' ping, a registered window message, which another thread
/// posts to a window, which hands it on to NVIDIA Reflex's frame pacer.
const PC_LATENCY_PING: &[&str] = &["PostMessageW", "RegisterWindowMessageW"];

/// `Program/gui-prototype`'s window: its main loop ends once the window is destroyed, and its window
/// class fills it white with a stock brush until the first frame is presented.
const GUI_PROTOTYPE: &[&str] = &["PostQuitMessage", "WHITE_BRUSH", "WM_DESTROY"];

fn main() {
    // `cargo run` sets this variable. Don't read it with `env!`, because that bakes the path into
    // the executable. Worktrees that share a target folder can also share the executable, so it
    // could overwrite the bindings of another worktree.
    let package_dir = std::env::var("CARGO_MANIFEST_DIR").expect("run this with `cargo run`");
    // `absolute` resolves the `..` segments and makes the separators consistent.
    let output_path = std::path::absolute(format!(
        "{package_dir}/../../Library/windows-bindings-raw/src/bindings.rs"
    ))
    .unwrap();

    // Bindgen's "minimal" style is the default, so there is no method that selects it. Don't call
    // `full()` or `sys()`, because those select the other styles.
    let changed = windows_bindgen::builder()
        .filters(
            [
                WINDOW,
                DISPLAYS,
                SHOWING_WINDOWS,
                INPUT,
                PERFORMANCE_COUNTER,
                SCAN_LINE,
                CONSOLE,
                WAITING_FOR_MESSAGES,
                KEY_NAMES,
                POWER_THROTTLING,
                SYNCHRONIZATION,
                MODULES,
                STREAMLINE,
                IMAGING,
                DIRECTWRITE,
                DXGI,
                D3D12,
                DEVICE_TREE,
                GUI_1,
                CURSORS,
                BACKGROUND_WINDOWS,
                GPU_PRIORITY,
                PRESENT_TIMING,
                PROCESSES,
                LOADED_MODULES,
                MEMORY_USAGE,
                WINDOW_BACKGROUND,
                PC_LATENCY_PING,
                GUI_PROTOTYPE,
            ]
            .concat(),
        )
        .output(&output_path)
        .write();

    let output_path = output_path.display();
    if changed {
        println!("Updated '{output_path}'");
    } else {
        println!("Already up to date: '{output_path}'");
    }
}
