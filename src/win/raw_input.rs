//! Raw keyboard input.

use std::ffi::c_void;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::UI::Input::{
    GetRawInputData, GetRawInputDeviceInfoW, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER,
    RID_INPUT, RIDEV_DEVNOTIFY, RIDEV_INPUTSINK, RIDI_DEVICENAME, RIM_TYPEKEYBOARD,
    RegisterRawInputDevices,
};

use super::from_wide;

const FAILED: u32 = u32::MAX;

pub struct KeyEvent {
    pub device: isize,
    pub flags: u16,
    pub vkey: u16,
}

/// Receives keys from all keyboards, also in the background, plus connect/disconnect events.
pub fn register(window: HWND) -> bool {
    let keyboards = RAWINPUTDEVICE {
        usUsagePage: 1,
        usUsage: 6,
        dwFlags: RIDEV_INPUTSINK | RIDEV_DEVNOTIFY,
        hwndTarget: window,
    };
    unsafe { RegisterRawInputDevices(&keyboards, 1, size_of::<RAWINPUTDEVICE>() as u32) != 0 }
}

/// Reads the key of a WM_INPUT message. None for synthetic input, which has no device.
pub fn read_key(lparam: LPARAM) -> Option<KeyEvent> {
    let mut input = RAWINPUT::default();
    let mut size = size_of::<RAWINPUT>() as u32;
    let read = unsafe {
        GetRawInputData(
            lparam as HRAWINPUT,
            RID_INPUT,
            (&raw mut input).cast::<c_void>(),
            &mut size,
            size_of::<RAWINPUTHEADER>() as u32,
        )
    };
    let is_key = read != FAILED && input.header.dwType == RIM_TYPEKEYBOARD;
    if !is_key || input.header.hDevice.is_null() {
        return None;
    }
    let key = unsafe { input.data.keyboard };
    Some(KeyEvent {
        device: input.header.hDevice as isize,
        flags: key.Flags,
        vkey: key.VKey,
    })
}

/// Device interface path, e.g. `\\?\HID#VID_...`.
pub fn device_name(device: isize) -> Option<String> {
    let query = |buffer: *mut c_void, size: &mut u32| unsafe {
        GetRawInputDeviceInfoW(device as _, RIDI_DEVICENAME, buffer, size)
    };
    let mut size = 0;
    if query(null_mut(), &mut size) == FAILED || size == 0 {
        return None;
    }
    let mut buffer = vec![0u16; size as usize];
    let copied = query(buffer.as_mut_ptr().cast(), &mut size);
    (copied != FAILED).then(|| from_wide(&buffer))
}
