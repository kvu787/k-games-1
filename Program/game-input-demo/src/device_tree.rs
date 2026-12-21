// Looks up what a device is connected through in Windows' device tree, which
// takes a few milliseconds a device, so it's on a thread of its own.

use std::sync::{Arc, OnceLock};

use windows_bindings_raw::*;

// A device's nodes, nearest first, or why there are none. Clones share the
// lookup.
#[derive(Clone, Debug, Default)]
pub struct Tree(Arc<OnceLock<Result<Vec<Node>, String>>>);

impl Tree {
    pub fn look_up(pnp_path: String) -> Self {
        let tree = Self::default();
        let result = tree.0.clone();
        std::thread::spawn(move || result.set(nodes(&pnp_path)));
        tree
    }

    pub fn known(result: Result<Vec<Node>, String>) -> Self {
        Self(Arc::new(OnceLock::from(result)))
    }

    // None while they're looked up.
    pub fn get(&self) -> Option<&Result<Vec<Node>, String>> {
        self.0.get()
    }
}

impl PartialEq for Tree {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.get() == other.get()
    }
}

// What Device Manager shows about a node, or "" for what Windows doesn't have.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Node {
    // Like "HID\VID_29EA&PID_0360&MI_01\7&39A24A11&0&0000".
    pub instance_id: String,
    // Its friendly name, or else its description.
    pub name: String,
    // The name that the device itself reports on its bus.
    pub bus_name: String,
    pub manufacturer: String,
    // Like "Keyboard" or "HIDClass".
    pub class: String,
    // Like "kbdhid".
    pub service: String,
    pub inf: String,
    // Like "Port_#0001.Hub_#0002".
    pub location: String,
    pub hardware_ids: Vec<String>,
}

// The computer and its buses, which every device is connected through, so the
// walk up the tree stops at the first.
const SYSTEM_CLASSES: [&str; 2] = ["System", "Computer"];

fn nodes(pnp_path: &str) -> Result<Vec<Node>, String> {
    if pnp_path.is_empty() {
        return Err("GameInput gives no PnP path".to_string());
    }
    let path = wide(pnp_path);
    let mut instance_id = Vec::new();
    unsafe {
        read_property(&mut instance_id, |kind, buffer, size| {
            CM_Get_Device_Interface_PropertyW(
                windows_core::PCWSTR(path.as_ptr()),
                &DEVPKEY_Device_InstanceId,
                kind,
                buffer,
                size,
                0,
            )
        })
        .map_err(|code| format!("Windows has no device interface at the PnP path ({code})"))?;
        let mut node: DEVINST = 0;
        let code = CM_Locate_DevNodeW(
            &mut node,
            instance_id.as_mut_ptr(),
            CM_LOCATE_DEVNODE_NORMAL as u32,
        );
        if code != CR_SUCCESS as u32 {
            return Err(format!(
                "Windows has no device {} ({})",
                text(&instance_id),
                describe(code)
            ));
        }

        let mut nodes = Vec::new();
        let mut current = node;
        loop {
            let class = string(current, &DEVPKEY_Device_Class);
            if !nodes.is_empty() && SYSTEM_CLASSES.contains(&class.as_str()) {
                break;
            }
            let friendly_name = string(current, &DEVPKEY_Device_FriendlyName);
            nodes.push(Node {
                instance_id: string(current, &DEVPKEY_Device_InstanceId),
                name: if friendly_name.is_empty() {
                    string(current, &DEVPKEY_Device_DeviceDesc)
                } else {
                    friendly_name
                },
                bus_name: string(current, &DEVPKEY_Device_BusReportedDeviceDesc),
                manufacturer: string(current, &DEVPKEY_Device_Manufacturer),
                class,
                service: string(current, &DEVPKEY_Device_Service),
                inf: string(current, &DEVPKEY_Device_DriverInfPath),
                location: string(current, &DEVPKEY_Device_LocationInfo),
                hardware_ids: strings(current, &DEVPKEY_Device_HardwareIds),
            });
            let mut parent: DEVINST = 0;
            if CM_Get_Parent(&mut parent, current, 0) != CR_SUCCESS as u32 {
                break;
            }
            current = parent;
        }
        Ok(nodes)
    }
}

unsafe fn string(node: DEVINST, key: &DEVPROPKEY) -> String {
    unsafe { strings(node, key) }.into_iter().next().unwrap_or_default()
}

unsafe fn strings(node: DEVINST, key: &DEVPROPKEY) -> Vec<String> {
    let mut buffer = Vec::new();
    let read = unsafe {
        read_property(&mut buffer, |kind, data, size| {
            CM_Get_DevNode_PropertyW(node, key, kind, data, size, 0)
        })
    };
    match read {
        Ok(()) => buffer
            .split(|&unit| unit == 0)
            .filter(|item| !item.is_empty())
            .map(String::from_utf16_lossy)
            .collect(),
        Err(_) => Vec::new(),
    }
}

// Reads a property into `buffer` as UTF-16 that ends in a zero, or a list of
// such strings that ends in another. `get` first says how big it is.
unsafe fn read_property(
    buffer: &mut Vec<u16>,
    get: impl Fn(*mut DEVPROPTYPE, *mut u8, *mut u32) -> CONFIGRET,
) -> Result<(), String> {
    let mut kind = DEVPROPTYPE::default();
    let mut size = 0u32;
    let code = get(&mut kind, std::ptr::null_mut(), &mut size);
    if code != CR_BUFFER_SMALL as u32 {
        return Err(describe(code));
    }
    buffer.resize((size as usize).div_ceil(2), 0);
    let code = get(&mut kind, buffer.as_mut_ptr().cast(), &mut size);
    if code != CR_SUCCESS as u32 {
        return Err(describe(code));
    }
    if !matches!(kind as i32, DEVPROP_TYPE_STRING | DEVPROP_TYPE_STRING_LIST) {
        return Err(format!("property of type {kind}"));
    }
    Ok(())
}

fn describe(code: CONFIGRET) -> String {
    format!("CONFIGRET {code}")
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn text(units: &[u16]) -> String {
    let end = units.iter().position(|&unit| unit == 0).unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}
