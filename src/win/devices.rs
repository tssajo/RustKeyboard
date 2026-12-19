//! Looks up the identity and name of a keyboard.

use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_DevNode_PropertyW, CM_Get_Device_Interface_PropertyW, CM_Get_Parent,
    CM_LOCATE_DEVNODE_NORMAL, CM_Locate_DevNodeW, CONFIGRET, CR_SUCCESS,
};
use windows_sys::Win32::Devices::Properties::{
    DEVPKEY_Device_BusReportedDeviceDesc, DEVPKEY_Device_ContainerId, DEVPKEY_Device_DeviceDesc,
    DEVPKEY_Device_FriendlyName, DEVPKEY_Device_InstanceId, DEVPROP_TYPE_GUID, DEVPROP_TYPE_STRING,
};
use windows_sys::Win32::Foundation::DEVPROPKEY;

use super::{from_wide, wide};
use crate::identity::{Keyboard, is_own_container, model, stable_id};

/// Property value. UTF-16 units, so strings are aligned.
type Value = [u16; 1024];

fn find(raw_name: &str) -> Option<Keyboard> {
    let instance_id = instance_id(raw_name)?;
    let node = locate(&instance_id)?;
    let container = container(node);
    Some(Keyboard {
        id: stable_id(container.as_deref(), &instance_id),
        model: model(&instance_id),
        name: name(node, container.as_deref()).unwrap_or(instance_id),
    })
}

/// Identifies a keyboard. Falls back to its raw input name (e.g. some virtual keyboards).
pub fn describe(raw_name: &str) -> Keyboard {
    find(raw_name).unwrap_or_else(|| Keyboard {
        id: format!("raw:{}", raw_name.to_ascii_uppercase()),
        model: model(raw_name),
        name: raw_name.to_string(),
    })
}

/// Runs a property query. None if it fails or the value has another type.
fn query(
    expected_kind: u32,
    call: impl FnOnce(*mut u32, *mut u8, *mut u32) -> CONFIGRET,
) -> Option<Value> {
    let mut value: Value = [0; 1024];
    let mut size = size_of::<Value>() as u32;
    let mut kind = 0;
    let result = call(&mut kind, value.as_mut_ptr().cast(), &mut size);
    (result == CR_SUCCESS && kind == expected_kind).then_some(value)
}

fn instance_id(raw_name: &str) -> Option<String> {
    let interface = wide(raw_name);
    let key = &DEVPKEY_Device_InstanceId;
    let value = query(DEVPROP_TYPE_STRING, |kind, value, size| unsafe {
        CM_Get_Device_Interface_PropertyW(interface.as_ptr(), key, kind, value, size, 0)
    })?;
    Some(from_wide(&value))
}

fn property(node: u32, key: &DEVPROPKEY, kind: u32) -> Option<Value> {
    query(kind, |kind, value, size| unsafe {
        CM_Get_DevNode_PropertyW(node, key, kind, value, size, 0)
    })
}

fn locate(instance_id: &str) -> Option<u32> {
    let id = wide(instance_id);
    let mut node = 0;
    let result = unsafe { CM_Locate_DevNodeW(&mut node, id.as_ptr(), CM_LOCATE_DEVNODE_NORMAL) };
    (result == CR_SUCCESS).then_some(node)
}

fn parent(node: u32) -> Option<u32> {
    let mut parent = 0;
    let result = unsafe { CM_Get_Parent(&mut parent, node, 0) };
    (result == CR_SUCCESS).then_some(parent)
}

fn text(node: u32, key: &DEVPROPKEY) -> Option<String> {
    let text = from_wide(&property(node, key, DEVPROP_TYPE_STRING)?);
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// Container ID in lowercase, without braces.
fn container(node: u32) -> Option<String> {
    let w = property(node, &DEVPKEY_Device_ContainerId, DEVPROP_TYPE_GUID)?;
    // GUID layout: u32, u16, u16, then 8 bytes in order.
    let b = [w[4], w[5], w[6], w[7]].map(u16::swap_bytes);
    Some(format!(
        "{:04x}{:04x}-{:04x}-{:04x}-{:04x}-{:04x}{:04x}{:04x}",
        w[1], w[0], w[2], w[3], b[0], b[1], b[2], b[3]
    ))
}

/// Product name reported by the device itself, else the Windows description.
fn name(node: u32, container_id: Option<&str>) -> Option<String> {
    let own = container_id.filter(|c| is_own_container(c));
    let model_of = |n| text(n, &DEVPKEY_Device_InstanceId).map(|id| model(&id));
    let own_model = model_of(node);
    // The topmost node has the product name. A built-in USB hub has another model.
    let reported = std::iter::successors(Some(node), |&n| parent(n))
        .take_while(|&n| own.is_some() && container(n).as_deref() == own)
        .take_while(|&n| model_of(n) == own_model)
        .filter_map(|n| text(n, &DEVPKEY_Device_BusReportedDeviceDesc))
        .last();
    reported
        .or_else(|| text(node, &DEVPKEY_Device_FriendlyName))
        .or_else(|| text(node, &DEVPKEY_Device_DeviceDesc))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::win::raw_input::device_name;
    use std::ptr::null_mut;
    use windows_sys::Win32::UI::Input::{
        GetRawInputDeviceList, RAWINPUTDEVICELIST, RIM_TYPEKEYBOARD,
    };

    /// Read-only. Run with: cargo test -- --ignored --nocapture
    #[test]
    #[ignore = "prints the keyboards of this PC"]
    fn print_keyboards() {
        let size = size_of::<RAWINPUTDEVICELIST>() as u32;
        let mut count = 0;
        unsafe { GetRawInputDeviceList(null_mut(), &mut count, size) };
        let mut devices = vec![RAWINPUTDEVICELIST::default(); count as usize];
        unsafe { GetRawInputDeviceList(devices.as_mut_ptr(), &mut count, size) };
        for device in devices.iter().filter(|d| d.dwType == RIM_TYPEKEYBOARD) {
            let raw_name = device_name(device.hDevice as isize).unwrap();
            println!("{raw_name}\n  {:?}", describe(&raw_name));
        }
    }
}
