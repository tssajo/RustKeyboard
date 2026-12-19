//! Stable keyboard identity.

/// A connected keyboard.
#[derive(Clone, Debug, PartialEq)]
pub struct Keyboard {
    /// Stable ID, see `stable_id`.
    pub id: String,
    /// "VID_xxxx&PID_xxxx", or empty if unknown.
    pub model: String,
    /// Readable name for the dialog.
    pub name: String,
}

/// Internal devices all share this container.
const SYSTEM_CONTAINER: &str = "00000000-0000-0000-ffff-ffffffffffff";
const EMPTY_CONTAINER: &str = "00000000-0000-0000-0000-000000000000";

/// True if the container ID belongs to one physical device.
pub fn is_own_container(container: &str) -> bool {
    !matches!(container, SYSTEM_CONTAINER | EMPTY_CONTAINER)
}

/// Container ID if it is specific to the device, else the instance ID.
pub fn stable_id(container: Option<&str>, instance_id: &str) -> String {
    match container {
        Some(c) if is_own_container(c) => format!("container:{c}"),
        _ => format!("instance:{}", instance_id.to_ascii_uppercase()),
    }
}

/// Extracts "VID_xxxx&PID_xxxx" from a USB or Bluetooth instance ID. Empty if absent.
pub fn model(instance_id: &str) -> String {
    let id = instance_id.to_ascii_uppercase();
    match (hex_after(&id, "VID"), hex_after(&id, "PID")) {
        (Some(vid), Some(pid)) => format!("VID_{vid}&PID_{pid}"),
        _ => String::new(),
    }
}

/// Last 4 hex digits after `key` and a separator. Bluetooth puts a prefix before the vendor ID.
fn hex_after<'a>(id: &'a str, key: &str) -> Option<&'a str> {
    let rest = id.split_once(key)?.1.strip_prefix(['_', '&'])?;
    let end = rest
        .find(|c: char| !c.is_ascii_hexdigit())
        .unwrap_or(rest.len());
    rest.get(end.checked_sub(4)?..end)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUID: &str = "cc023e82-0b11-56a2-b7d5-9d453007e1f6";

    #[test]
    fn own_container_is_the_identity() {
        let id = stable_id(Some(GUID), r"HID\VID_05AC&PID_0250&MI_00\8&15cf774&0&0000");
        assert_eq!(id, format!("container:{GUID}"));
    }

    #[test]
    fn shared_or_missing_container_falls_back_to_instance() {
        for container in [Some(SYSTEM_CONTAINER), Some(EMPTY_CONTAINER), None] {
            let id = stable_id(container, r"HID\INTC816&Col01\3&27ef53f1&0&0000");
            assert_eq!(id, r"instance:HID\INTC816&COL01\3&27EF53F1&0&0000");
        }
    }

    #[test]
    fn model_from_usb() {
        let id = r"HID\VID_05ac&PID_0250&MI_00\8&15CF774&0&0000";
        assert_eq!(model(id), "VID_05AC&PID_0250");
    }

    #[test]
    fn model_from_bluetooth() {
        let classic = r"HID\{00001124-0000-1000-8000-00805F9B34FB}_VID&000205AC_PID&0255&COL01\9&1";
        assert_eq!(model(classic), "VID_05AC&PID_0255");
        let low_energy = r"HID\{00001812-0000-1000-8000-00805F9B34FB}_DEV_VID&02046D_PID&B342\9&1";
        assert_eq!(model(low_energy), "VID_046D&PID_B342");
    }

    #[test]
    fn no_model_for_internal_devices() {
        assert_eq!(model(r"ACPI\PNP0303\4&2436B645&0"), "");
        assert_eq!(model(r"HID\CONVERTEDDEVICE&COL01\5&51A60F0&0&0000"), "");
        assert_eq!(model(r"HID\VID_1&PID_2\0"), "");
    }
}
