//! Installed keyboard layouts and the global switch.

use std::ptr::null_mut;

use windows_sys::Win32::Globalization::{
    GetLocaleInfoEx, LCIDToLocaleName, LOCALE_SLOCALIZEDDISPLAYNAME,
};
use windows_sys::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows_sys::Win32::System::StationsAndDesktops::{
    BSF_POSTMESSAGE, BSM_APPLICATIONS, BroadcastSystemMessageW,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, GetKeyboardLayoutList};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, SPI_SETDEFAULTINPUTLANG, SPIF_SENDCHANGE,
    SystemParametersInfoW, WM_INPUTLANGCHANGEREQUEST,
};

use super::{from_wide, registry};
use crate::layout::Layout;

const LAYOUTS_KEY: &str = r"SYSTEM\CurrentControlSet\Control\Keyboard Layouts";

pub fn installed() -> Vec<Layout> {
    let count = unsafe { GetKeyboardLayoutList(0, null_mut()) };
    let mut handles = vec![null_mut(); count as usize];
    let count = unsafe { GetKeyboardLayoutList(count, handles.as_mut_ptr()) };
    handles.truncate(count as usize);
    handles
        .into_iter()
        .map(|h| Layout::from_handle(h as isize))
        .collect()
}

pub fn installed_with_names() -> Vec<(Layout, String)> {
    installed().into_iter().map(|l| (l, name(l))).collect()
}

/// "Language / layout name".
fn name(layout: Layout) -> String {
    let language = language_name(layout.language());
    format!("{language} / {}", layout_name(layout))
}

/// Layout name without the language, e.g. "Hungarian 101-key".
pub fn layout_name(layout: Layout) -> String {
    layout
        .klid(find_by_layout_id)
        .and_then(|klid| layout_value(&klid, "Layout Text"))
        .unwrap_or_else(|| "unknown layout".to_string())
}

fn layout_value(klid: &str, value: &str) -> Option<String> {
    let key = format!(r"{LAYOUTS_KEY}\{klid}");
    registry::read_string(HKEY_LOCAL_MACHINE, &key, value)
}

fn find_by_layout_id(id: u32) -> Option<String> {
    registry::subkeys(HKEY_LOCAL_MACHINE, LAYOUTS_KEY)
        .into_iter()
        .find(|klid| {
            layout_value(klid, "Layout Id").is_some_and(|v| u32::from_str_radix(&v, 16) == Ok(id))
        })
}

fn language_name(language: u32) -> String {
    let mut locale = [0u16; 85];
    let mut name = [0u16; 256];
    unsafe {
        LCIDToLocaleName(language, locale.as_mut_ptr(), locale.len() as i32, 0);
        GetLocaleInfoEx(
            locale.as_ptr(),
            LOCALE_SLOCALIZEDDISPLAYNAME,
            name.as_mut_ptr(),
            name.len() as i32,
        );
    }
    from_wide(&name)
}

/// Foreground window and its layout.
pub fn foreground() -> (isize, Layout) {
    unsafe {
        let window = GetForegroundWindow();
        let thread = GetWindowThreadProcessId(window, null_mut());
        let layout = Layout::from_handle(GetKeyboardLayout(thread) as isize);
        (window as isize, layout)
    }
}

/// Switches all programs and the system default. Global on purpose.
pub fn switch_all(layout: Layout) {
    let mut recipients = BSM_APPLICATIONS;
    let mut handle = layout.to_handle();
    // Errors are ignored: some windows refuse, and Windows may report false failures.
    unsafe {
        BroadcastSystemMessageW(
            BSF_POSTMESSAGE,
            &mut recipients,
            WM_INPUTLANGCHANGEREQUEST,
            0,
            handle,
        );
        SystemParametersInfoW(
            SPI_SETDEFAULTINPUTLANG,
            0,
            (&raw mut handle).cast(),
            SPIF_SENDCHANGE,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Read-only. Run with: cargo test -- --ignored --nocapture
    #[test]
    #[ignore = "prints the layouts of this PC"]
    fn print_layouts() {
        for (layout, name) in installed_with_names() {
            println!("{:08X} {name}", layout.0);
        }
        println!("foreground: {:08X}", foreground().1.0);
    }
}
