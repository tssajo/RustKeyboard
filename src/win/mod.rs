//! Thin wrappers around Win32.

pub mod devices;
pub mod dialog;
pub mod layouts;
pub mod menu;
pub mod raw_input;
pub mod registry;
pub mod startup;
pub mod tray;

use std::ptr::null;

use windows_sys::Win32::Foundation::HINSTANCE;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

pub const APP_NAME: &str = "RustKeyboard";
/// Same text in the dialog and the menu.
const IGNORE_DEVICE: &str = "Ignore this device";

/// NUL-terminated UTF-16.
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Reads UTF-16 up to the first NUL.
pub fn from_wide(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

/// Escapes "&", which marks an access key in buttons and menus.
fn without_access_key(text: &str) -> String {
    text.replace('&', "&&")
}

pub fn instance() -> HINSTANCE {
    unsafe { GetModuleHandleW(null()) }
}
