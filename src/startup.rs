use std::os::windows::ffi::OsStrExt;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ,
};

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

fn command() -> Option<Vec<u8>> {
    let exe = std::env::current_exe().ok()?;
    Some(
        std::iter::once('"' as u16)
            .chain(exe.as_os_str().encode_wide())
            .chain(['"' as u16, 0])
            .flat_map(u16::to_le_bytes)
            .collect(),
    )
}

fn open(access: windows::Win32::System::Registry::REG_SAM_FLAGS) -> Option<HKEY> {
    let path = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let mut key = HKEY::default();
    let result = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(path.as_ptr()),
            None,
            access,
            &mut key,
        )
    };
    (result == ERROR_SUCCESS).then_some(key)
}

pub fn enabled() -> Option<bool> {
    let expected = command()?;
    let key = open(KEY_QUERY_VALUE)?;
    let name = wide("NoiseGen");
    let mut kind = REG_SZ;
    let mut size = 0;
    let result = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(name.as_ptr()),
            None,
            Some(&mut kind),
            None,
            Some(&mut size),
        )
    };
    let value = if result == ERROR_FILE_NOT_FOUND {
        Some(false)
    } else if result == ERROR_SUCCESS && kind == REG_SZ {
        let mut data = vec![0; size as usize];
        let result = unsafe {
            RegQueryValueExW(
                key,
                PCWSTR(name.as_ptr()),
                None,
                Some(&mut kind),
                Some(data.as_mut_ptr()),
                Some(&mut size),
            )
        };
        if result == ERROR_SUCCESS && kind == REG_SZ {
            data.truncate(size as usize);
            Some(data == expected)
        } else {
            None
        }
    } else {
        None
    };
    let _ = unsafe { RegCloseKey(key) };
    value
}

pub fn set(enabled: bool) -> bool {
    let data = if enabled {
        match command() {
            Some(data) => Some(data),
            None => return false,
        }
    } else {
        None
    };
    let Some(key) = open(KEY_SET_VALUE) else {
        return false;
    };
    let name = wide("NoiseGen");
    let result = unsafe {
        if let Some(data) = &data {
            RegSetValueExW(key, PCWSTR(name.as_ptr()), None, REG_SZ, Some(data))
        } else {
            RegDeleteValueW(key, PCWSTR(name.as_ptr()))
        }
    };
    let _ = unsafe { RegCloseKey(key) };
    result == ERROR_SUCCESS || (!enabled && result == ERROR_FILE_NOT_FOUND)
}
