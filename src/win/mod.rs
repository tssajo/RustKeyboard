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

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::null_mut;
    use windows_sys::Win32::System::Threading::{
        GR_GDIOBJECTS, GR_USEROBJECTS, GetCurrentProcess, GetGuiResources, GetProcessHandleCount,
    };

    /// Handles, GDI objects and USER objects of this process.
    fn resources() -> [u32; 3] {
        let mut handles = 0;
        unsafe {
            let process = GetCurrentProcess();
            GetProcessHandleCount(process, &mut handles);
            let gdi = GetGuiResources(process, GR_GDIOBJECTS);
            [handles, gdi, GetGuiResources(process, GR_USEROBJECTS)]
        }
    }

    /// Run alone, other tests change the counts: cargo test resource -- --ignored --nocapture
    #[test]
    #[ignore = "counts the resources of the whole process"]
    fn no_resource_leaks() {
        let use_everything = || {
            menu::build_for_test();
            startup::is_enabled();
            layouts::foreground();
            // Without a window no icon appears, but it is still loaded and freed.
            tray::add_icon(null_mut());
        };
        // Windows sets up some resources on first use.
        (0..20).for_each(|_| use_everything());
        let before = resources();
        (0..1000).for_each(|_| use_everything());
        let after = resources();
        println!("handles, GDI, USER: {before:?} -> {after:?}");
        for (before, after) in before.into_iter().zip(after) {
            assert!(after <= before + 10);
        }
    }
}
