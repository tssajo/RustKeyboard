//! Registry access.

use std::io;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{ERROR_SUCCESS, WIN32_ERROR};
use windows_sys::Win32::System::Registry::{
    HKEY, KEY_READ, REG_SZ, RRF_RT_REG_SZ, RegCloseKey, RegDeleteKeyValueW, RegEnumKeyExW,
    RegGetValueW, RegOpenKeyExW, RegSetKeyValueW,
};

use super::{from_wide, wide};

pub fn read_string(root: HKEY, key: &str, value: &str) -> Option<String> {
    let mut buffer = [0u16; 1024];
    let mut size = size_of_val(&buffer) as u32;
    let result = unsafe {
        RegGetValueW(
            root,
            wide(key).as_ptr(),
            wide(value).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut size,
        )
    };
    (result == ERROR_SUCCESS).then(|| from_wide(&buffer))
}

pub fn write_string(root: HKEY, key: &str, value: &str, data: &str) -> io::Result<()> {
    let data = wide(data);
    check(unsafe {
        RegSetKeyValueW(
            root,
            wide(key).as_ptr(),
            wide(value).as_ptr(),
            REG_SZ,
            data.as_ptr().cast(),
            size_of_val(data.as_slice()) as u32,
        )
    })
}

pub fn delete_value(root: HKEY, key: &str, value: &str) -> io::Result<()> {
    check(unsafe { RegDeleteKeyValueW(root, wide(key).as_ptr(), wide(value).as_ptr()) })
}

pub fn subkeys(root: HKEY, key: &str) -> Vec<String> {
    let mut handle = null_mut();
    let opened = unsafe { RegOpenKeyExW(root, wide(key).as_ptr(), 0, KEY_READ, &mut handle) };
    if opened != ERROR_SUCCESS {
        return Vec::new();
    }
    let names = (0..)
        .map_while(|index| {
            // Key names have at most 255 characters.
            let mut name = [0u16; 256];
            let mut length = name.len() as u32;
            let result = unsafe {
                RegEnumKeyExW(
                    handle,
                    index,
                    name.as_mut_ptr(),
                    &mut length,
                    null(),
                    null_mut(),
                    null_mut(),
                    null_mut(),
                )
            };
            (result == ERROR_SUCCESS).then(|| from_wide(&name))
        })
        .collect();
    unsafe { RegCloseKey(handle) };
    names
}

fn check(result: WIN32_ERROR) -> io::Result<()> {
    match result {
        ERROR_SUCCESS => Ok(()),
        error => Err(io::Error::from_raw_os_error(error as i32)),
    }
}
