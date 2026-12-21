//! Generates `Library/windows-bindings-raw/src/bindings.rs`.
//!
//! Bindgen pulls in the types that a signature mentions, but these must be listed explicitly:
//!
//! - Enums, to get their values. Otherwise, you only get an `i32` alias for the enum type.
//! - Interfaces, to call their methods. An interface name brings in all of its own methods, and
//!   `IDXGISwapChain::{GetBuffer, Present}` brings in only those.
//! - Parent interfaces, to call the methods they declare. For example, `Present` can't be called on
//!   an `IDXGISwapChain3` unless it's listed for `IDXGISwapChain`.

const WINDOW: &[&str] = &[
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
    "MONITORINFO",
    "RECT",
];

const DISPLAYS: &[&str] = &[
    "DisplayConfigGetDeviceInfo",
    "EnumDisplayMonitors",
    "GetDisplayConfigBufferSizes",
    "GetDpiForMonitor",
    "QueryDisplayConfig",
    "DISPLAYCONFIG_DEVICE_INFO_TYPE",
    "DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY",
    "MONITOR_DPI_TYPE",
    "E_FAIL",
    "E_INVALIDARG",
    "ERROR_INSUFFICIENT_BUFFER",
    "ERROR_SUCCESS",
    "MONITORINFOF_PRIMARY",
    "QDC_ONLY_ACTIVE_PATHS",
    "DISPLAYCONFIG_SOURCE_DEVICE_NAME",
    "DISPLAYCONFIG_TARGET_DEVICE_NAME",
    "MONITORINFOEXW",
];

const SHOWING_WINDOWS: &[&str] = &[
    "ShowWindow",
    "GWLP_USERDATA",
    "SW_SHOW",
    "WM_PAINT",
];

const INPUT: &[&str] = &[
    "ClientToScreen",
    "ClipCursor",
    "GetAsyncKeyState",
    "GetClipCursor",
    "GetCursorPos",
    "GetForegroundWindow",
    "GetSystemMetrics",
    "IsIconic",
    "SetCursorPos",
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

const PERFORMANCE_COUNTER: &[&str] = &["QueryPerformanceCounter", "QueryPerformanceFrequency"];

const SCAN_LINE: &[&str] = &[
    "D3DKMTCloseAdapter",
    "D3DKMTGetScanLine",
    "D3DKMTOpenAdapterFromGdiDisplayName",
    "GetCurrentThread",
    "SetThreadPriority",
    "THREAD_PRIORITY_TIME_CRITICAL",
];

const CONSOLE: &[&str] = &["AttachConsole", "ATTACH_PARENT_PROCESS"];

const WAITING_FOR_MESSAGES: &[&str] = &["MsgWaitForMultipleObjects", "QS_ALLINPUT"];

const KEY_NAMES: &[&str] = &["GetKeyNameTextW", "MapVirtualKeyW", "MAPVK_VK_TO_VSC_EX"];

const POWER_THROTTLING: &[&str] = &[
    "GetCurrentProcess",
    "SetProcessInformation",
    "PROCESS_POWER_THROTTLING_CURRENT_VERSION",
    "PROCESS_POWER_THROTTLING_EXECUTION_SPEED",
    "ProcessPowerThrottling",
    "PROCESS_POWER_THROTTLING_STATE",
];

const SYNCHRONIZATION: &[&str] = &[
    "CloseHandle",
    "CreateEventW",
    "WaitForSingleObject",
    "INFINITE",
    "WAIT_OBJECT_0",
];

const MODULES: &[&str] = &[
    "GetModuleFileNameW",
    "GetModuleHandleExW",
    "GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS",
    "GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT",
];

/// Checking NVIDIA Streamline's signatures, and loading it.
const STREAMLINE: &[&str] = &[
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
    "CERT_STRONG_SIGN_PARA",
    "CMSG_SIGNER_INFO",
    "WINTRUST_DATA",
    "WINTRUST_FILE_INFO",
    "WINTRUST_SIGNATURE_SETTINGS",
];

const IMAGING: &[&str] = &[
    "CoCreateInstance",
    "CoInitializeEx",
    "IWICBitmapEncoder::{Commit, CreateNewFrame, Initialize}",
    "IWICBitmapFrameEncode::{Commit, Initialize, SetPixelFormat, SetSize, WritePixels}",
    "IWICImagingFactory::{CreateEncoder, CreateStream}",
    "IWICStream::InitializeFromFilename",
    "CLSCTX",
    "COINIT",
    "WICBitmapEncoderCacheOption",
    "CLSID_WICImagingFactory",
    "GENERIC_WRITE",
    "GUID_ContainerFormatPng",
    "GUID_WICPixelFormat24bppBGR",
];

const DIRECTWRITE: &[&str] = &[
    "DWriteCreateFactory",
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
    "DWRITE_FONT_METRICS",
    "DWRITE_GLYPH_RUN_DESCRIPTION",
    "DWRITE_HIT_TEST_METRICS",
    "DWRITE_LINE_METRICS",
    "DWRITE_TEXT_METRICS",
];

const DXGI: &[&str] = &[
    "CreateDXGIFactory2",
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
    "DXGI_FEATURE",
    "DXGI_FORMAT",
    "DXGI_GPU_PREFERENCE",
    "DXGI_MEMORY_SEGMENT_GROUP",
    "DXGI_SWAP_CHAIN_FLAG",
    "DXGI_SWAP_EFFECT",
    "DXGI_CREATE_FACTORY_DEBUG",
    "DXGI_MWA_NO_ALT_ENTER",
    "DXGI_MWA_NO_WINDOW_CHANGES",
    "DXGI_PRESENT_ALLOW_TEARING",
    "DXGI_USAGE_RENDER_TARGET_OUTPUT",
];

const D3D12: &[&str] = &[
    "D3D12CreateDevice",
    "D3D12GetDebugInterface",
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
    "D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING",
    "D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES",
    "D3D12_TEXTURE_DATA_PITCH_ALIGNMENT",
];

const DEVICE_TREE: &[&str] = &[
    "CM_Get_Device_Interface_PropertyW",
    "CM_Get_DevNode_PropertyW",
    "CM_Get_Parent",
    "CM_Locate_DevNodeW",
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

const GUI_1: &[&str] = &[
    "DestroyWindow",
    "SetCursor",
    "WM_CLOSE",
    "WM_ERASEBKGND",
    "WM_SETCURSOR",
    "WS_EX_APPWINDOW",
];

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

const BACKGROUND_WINDOWS: &[&str] = &[
    "GWL_EXSTYLE",
    "HWND_BOTTOM",
    "SWP_NOMOVE",
    "SWP_NOSIZE",
    "WS_EX_NOACTIVATE",
];

const GPU_PRIORITY: &[&str] = &[
    "D3DKMTGetProcessSchedulingPriorityClass",
    "D3DKMTSetProcessSchedulingPriorityClass",
    "D3DKMT_SCHEDULINGPRIORITYCLASS",
];

const PRESENT_TIMING: &[&str] = &[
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
    "_TDH_IN_TYPE",
    "PROPERTY_FLAGS",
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
    "ENABLE_TRACE_PARAMETERS",
    "EVENT_FILTER_DESCRIPTOR",
    "EVENT_RECORD",
    "EVENT_TRACE_LOGFILEW",
    "EVENT_TRACE_PROPERTIES",
    "TRACE_EVENT_INFO",
];

const PROCESSES: &[&str] = &[
    "CreateToolhelp32Snapshot",
    "Process32FirstW",
    "Process32NextW",
    "TH32CS_SNAPPROCESS",
    "PROCESSENTRY32W",
];

const LOADED_MODULES: &[&str] = &[
    "Module32FirstW",
    "Module32NextW",
    "TH32CS_SNAPMODULE",
    "MODULEENTRY32W",
];

const MEMORY_USAGE: &[&str] = &["GetProcessMemoryInfo", "PROCESS_MEMORY_COUNTERS_EX"];

const WINDOW_BACKGROUND: &[&str] = &[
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
    "DC_BRUSH",
    "MONITOR_DEFAULTTOPRIMARY",
    "PRF_CLIENT",
    "PRF_ERASEBKGND",
    "WM_PRINT",
];

const PC_LATENCY_PING: &[&str] = &["PostMessageW", "RegisterWindowMessageW"];

const GUI_PROTOTYPE: &[&str] = &["PostQuitMessage", "WHITE_BRUSH", "WM_DESTROY"];

fn main() {
    // Not `env!`, which bakes the path into the executable, as worktrees that share a target folder
    // can share the executable too, and overwrite each other's bindings.
    let package_dir = std::env::var("CARGO_MANIFEST_DIR").expect("run this with `cargo run`");
    let output_path = std::path::absolute(format!(
        "{package_dir}/../../Library/windows-bindings-raw/src/bindings.rs"
    ))
    .unwrap();

    // Without `full()` or `sys()`, bindgen uses its "minimal" style.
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
