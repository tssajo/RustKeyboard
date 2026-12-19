//! "Start with Windows" through the per-user Run key. Needs no administrator rights.

use std::{env, io};

use windows_sys::Win32::System::Registry::HKEY_CURRENT_USER;

use super::{APP_NAME, registry};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

pub fn is_enabled() -> bool {
    registry::read_string(HKEY_CURRENT_USER, RUN_KEY, APP_NAME).is_some()
}

pub fn set_enabled(enabled: bool) -> io::Result<()> {
    if enabled {
        let command = format!("\"{}\"", env::current_exe()?.display());
        registry::write_string(HKEY_CURRENT_USER, RUN_KEY, APP_NAME, &command)
    } else {
        registry::delete_value(HKEY_CURRENT_USER, RUN_KEY, APP_NAME)
    }
}
