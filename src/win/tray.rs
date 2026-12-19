//! Notification area icon.

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Controls::{LIM_SMALL, LoadIconMetric};
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON, WM_APP};

use super::{APP_NAME, instance, wide};

/// Sent by the icon. `lparam` holds the mouse message.
pub const WM_TRAY: u32 = WM_APP + 1;

/// Must match assets/app.rc.
const ICON_ID: usize = 1;

fn icon_data(window: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: 1,
        ..Default::default()
    }
}

/// Runs `f` with the icon, then frees it.
pub fn with_icon(f: impl FnOnce(HICON)) {
    let mut icon = std::ptr::null_mut();
    unsafe { LoadIconMetric(instance(), ICON_ID as _, LIM_SMALL, &mut icon) };
    f(icon);
    unsafe { DestroyIcon(icon) };
}

pub fn add_icon(window: HWND) {
    let mut data = icon_data(window);
    data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    data.uCallbackMessage = WM_TRAY;
    let tip = format!("{APP_NAME} {}", env!("CARGO_PKG_VERSION"));
    for (to, from) in data.szTip.iter_mut().zip(wide(&tip)) {
        *to = from;
    }
    // The shell keeps its own copy of the icon.
    with_icon(|icon| {
        data.hIcon = icon;
        // May fail before Explorer is ready. TaskbarCreated adds it later.
        unsafe { Shell_NotifyIconW(NIM_ADD, &data) };
    });
}

pub fn remove_icon(window: HWND) {
    unsafe { Shell_NotifyIconW(NIM_DELETE, &icon_data(window)) };
}
