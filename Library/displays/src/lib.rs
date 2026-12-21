// Finds the displays, and gives each one an identifier: a hash of the
// monitor's device path, which Windows makes from the monitor's model and the
// GPU output it's plugged into. So a monitor keeps its identifier across
// restarts, but gets a new one on another output.

use windows_bindings_raw::*;
use windows_core::{BOOL, Result};

// Crockford's Base32, which has no letters that look like others.
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const IDENTIFIER_LENGTH: usize = 6;

pub struct Display {
    pub identifier: String,
    pub name: String,
    pub connection: &'static str,
    // The GDI device name, like \\.\DISPLAY1, if Windows doesn't report a
    // monitor, like over Remote Desktop. It can change between runs.
    pub device_path: String,
    pub monitor: HMONITOR,
    // In physical pixels, with and without the taskbar.
    pub area: RECT,
    pub work_area: RECT,
    pub primary: bool,
    pub dpi: u32,
    // In hertz.
    pub refresh_rate: Option<f64>,
}

impl Display {
    pub fn width(&self) -> i32 {
        self.area.right - self.area.left
    }

    pub fn height(&self) -> i32 {
        self.area.bottom - self.area.top
    }

    pub fn details(&self) -> String {
        let mut details = format!("{} x {}", self.width(), self.height());
        if let Some(rate) = self.refresh_rate {
            let rate = format!("{rate:.2}");
            details += &format!(", {} Hz", rate.trim_end_matches('0').trim_end_matches('.'));
        }
        let scale = (self.dpi * 100).div_ceil(USER_DEFAULT_SCREEN_DPI as u32);
        details += &format!(", {scale}% scale, {}", self.connection);
        details
    }
}

// From left to right. Windows tells a thread that isn't per-monitor DPI aware
// that every display is at 96 DPI, and scales its areas to match, so this
// makes the thread aware while it asks.
pub fn enumerate() -> Result<Vec<Display>> {
    let _aware = PerMonitorAware::new();
    let targets = unsafe { targets() }.unwrap_or_default();
    let mut displays = Vec::new();
    for monitor in monitors()? {
        let mut info = MONITORINFOEXW::default();
        info.base.cbSize = size_of::<MONITORINFOEXW>() as u32;
        unsafe { GetMonitorInfoW(monitor, (&raw mut info).cast()) }.ok()?;
        let gdi_name = from_wide(&info.szDevice);
        let mut dpi = [USER_DEFAULT_SCREEN_DPI as u32; 2];
        unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi[0], &mut dpi[1]) }.ok()?;

        let display = |name: String, connection, device_path: String, refresh_rate| Display {
            identifier: identifier(&device_path),
            name,
            connection,
            device_path,
            monitor,
            area: info.base.rcMonitor,
            work_area: info.base.rcWork,
            primary: info.base.dwFlags & MONITORINFOF_PRIMARY as u32 != 0,
            dpi: dpi[0],
            refresh_rate,
        };
        // Monitors that clone each other share an HMONITOR.
        let count = displays.len();
        for target in targets.iter().filter(|target| target.gdi_name == gdi_name) {
            let connection = connection(target.output_technology);
            let name = if !target.name.is_empty() {
                target.name.clone()
            } else if connection == "Built in" {
                "Built-in display".to_string()
            } else {
                "Unnamed display".to_string()
            };
            let device_path = if target.device_path.is_empty() {
                gdi_name.clone()
            } else {
                target.device_path.clone()
            };
            displays.push(display(name, connection, device_path, target.refresh_rate));
        }
        if displays.len() == count {
            displays.push(display(gdi_name.clone(), "Other", gdi_name.clone(), None));
        }
    }
    displays.sort_by(|a, b| {
        (a.area.left, a.area.top, &a.identifier).cmp(&(b.area.left, b.area.top, &b.identifier))
    });
    Ok(displays)
}

struct PerMonitorAware(DPI_AWARENESS_CONTEXT);

impl PerMonitorAware {
    fn new() -> Self {
        Self(unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) })
    }
}

impl Drop for PerMonitorAware {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { SetThreadDpiAwarenessContext(self.0) };
        }
    }
}

// `Primary`, for each program's HumanRun.ps1, is the primary display.
pub fn find<'a>(displays: &'a [Display], identifier: &str) -> std::result::Result<&'a Display, String> {
    displays
        .iter()
        .find(|display| {
            display.identifier.eq_ignore_ascii_case(identifier)
                || (display.primary && identifier.eq_ignore_ascii_case("Primary"))
        })
        .ok_or_else(|| {
            let connected: Vec<&str> = displays.iter().map(|display| display.identifier.as_str()).collect();
            format!("The display {identifier} isn't connected. These are: {}.", connected.join(", "))
        })
}

fn monitors() -> Result<Vec<HMONITOR>> {
    unsafe extern "system" fn add(
        monitor: HMONITOR,
        _dc: HDC,
        _area: *mut RECT,
        monitors: LPARAM,
    ) -> BOOL {
        unsafe { (*(monitors as *mut Vec<HMONITOR>)).push(monitor) };
        true.into()
    }
    let mut monitors = Vec::new();
    unsafe { EnumDisplayMonitors(core::ptr::null_mut(), core::ptr::null(), Some(add), &raw mut monitors as LPARAM) }
        .ok()?;
    Ok(monitors)
}

struct Target {
    gdi_name: String,
    name: String,
    device_path: String,
    output_technology: DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY,
    refresh_rate: Option<f64>,
}

unsafe fn targets() -> Result<Vec<Target>> {
    let flags = QDC_ONLY_ACTIVE_PATHS as u32;
    let paths = loop {
        let (mut path_count, mut mode_count) = (0, 0);
        check(unsafe { GetDisplayConfigBufferSizes(flags, &mut path_count, &mut mode_count) })?;
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
        let error = unsafe {
            QueryDisplayConfig(
                flags,
                &mut path_count,
                paths.as_mut_ptr(),
                &mut mode_count,
                modes.as_mut_ptr(),
                std::ptr::null_mut(),
            )
        };
        // A display came on between the two calls.
        if error == ERROR_INSUFFICIENT_BUFFER {
            continue;
        }
        check(error)?;
        paths.truncate(path_count as usize);
        break paths;
    };

    let mut targets = Vec::new();
    for path in &paths {
        let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                adapterId: path.sourceInfo.adapterId,
                id: path.sourceInfo.id,
            },
            ..Default::default()
        };
        if unsafe { DisplayConfigGetDeviceInfo(&mut source.header) } != ERROR_SUCCESS {
            continue;
        }
        let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32,
                adapterId: path.targetInfo.adapterId,
                id: path.targetInfo.id,
            },
            ..Default::default()
        };
        if unsafe { DisplayConfigGetDeviceInfo(&mut target.header) } != ERROR_SUCCESS {
            continue;
        }

        let rate = path.targetInfo.refreshRate;
        targets.push(Target {
            gdi_name: from_wide(&source.viewGdiDeviceName),
            name: from_wide(&target.monitorFriendlyDeviceName),
            device_path: from_wide(&target.monitorDevicePath),
            output_technology: path.targetInfo.outputTechnology,
            refresh_rate: (rate.Numerator != 0 && rate.Denominator != 0)
                .then(|| rate.Numerator as f64 / rate.Denominator as f64),
        });
    }
    Ok(targets)
}

fn connection(technology: DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY) -> &'static str {
    match technology {
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HD15 => "VGA",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DVI => "DVI",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HDMI => "HDMI",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EXTERNAL => "DisplayPort",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_USB_TUNNEL => "DisplayPort over USB",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS
        | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED
        | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED
        | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL => "Built in",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_MIRACAST => "Miracast",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INDIRECT_WIRED => "Indirect display",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INDIRECT_VIRTUAL => "Virtual display",
        _ => "Other",
    }
}

// FNV-1a, as std's hasher may change between Rust versions. Its top bits
// depend on every bit of the input. Device paths are case-insensitive.
fn identifier(device_path: &str) -> String {
    let mut hash: u64 = 0xCBF2_9CE4_8422_2325;
    for byte in device_path.to_ascii_lowercase().bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x0100_0000_01B3);
    }
    (1..=IDENTIFIER_LENGTH)
        .map(|index| ALPHABET[(hash >> (64 - 5 * index)) as usize & 31] as char)
        .collect()
}

fn from_wide(text: &[u16]) -> String {
    let length = text
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(text.len());
    String::from_utf16_lossy(&text[..length])
}

fn check(error: i32) -> Result<()> {
    if error == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(std::io::Error::from_raw_os_error(error).into())
    }
}
