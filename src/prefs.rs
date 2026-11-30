//! The one persisted thing: which colour is playing. Per-user, under HKCU — the same
//! posture as the Start-with-Windows Run key in `startup.rs`. Silent on every failure;
//! a corrupt or hostile value reads as Off, never a panic.

use windows::core::PCWSTR;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY_CURRENT_USER, REG_SZ,
};

const KEY: &str = "Software\\NoiseGen";
const VALUE: &str = "Colour";

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

fn parse(value: &str) -> Option<usize> {
    let value = value.trim().to_ascii_lowercase();
    if value.is_empty() {
        return None;
    }
    crate::COLOURS.iter().position(|c| *c == value)
}

fn get(read: impl FnOnce() -> Option<String>) -> Option<usize> {
    read().and_then(|v| parse(&v))
}

fn set(colour: Option<usize>, write: impl FnOnce(&str) -> bool, delete: impl FnOnce() -> bool) {
    match colour {
        Some(i) => {
            if let Some(name) = crate::COLOURS.get(i) {
                let _ = write(name);
            }
        }
        None => {
            let _ = delete();
        }
    }
}

pub fn load() -> Option<usize> {
    get(read_registry)
}

pub fn store(colour: Option<usize>) {
    set(colour, write_registry, delete_registry)
}

fn open(
    access: windows::Win32::System::Registry::REG_SAM_FLAGS,
) -> Option<windows::Win32::System::Registry::HKEY> {
    let path = wide(KEY);
    let mut key = windows::Win32::System::Registry::HKEY::default();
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

fn read_registry() -> Option<String> {
    let key = open(windows::Win32::System::Registry::KEY_READ)?;
    let name = wide(VALUE);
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
    if result != ERROR_SUCCESS || kind != REG_SZ {
        let _ = unsafe { RegCloseKey(key) };
        return None;
    }
    let mut data = vec![0u8; size as usize];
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
    let _ = unsafe { RegCloseKey(key) };
    if result != ERROR_SUCCESS || kind != REG_SZ {
        return None;
    }
    let (pairs, _) = data.as_chunks::<2>();
    let units: Vec<u16> = pairs
        .iter()
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .collect();
    let end = units.iter().position(|&c| c == 0).unwrap_or(units.len());
    Some(String::from_utf16_lossy(&units[..end]))
}

fn write_registry(value: &str) -> bool {
    let path = wide(KEY);
    let mut key = windows::Win32::System::Registry::HKEY::default();
    let result = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(path.as_ptr()),
            None,
            PCWSTR::null(),
            windows::Win32::System::Registry::REG_OPTION_NON_VOLATILE,
            windows::Win32::System::Registry::KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
    };
    if result != ERROR_SUCCESS {
        return false;
    }
    let name = wide(VALUE);
    let data = wide(value);
    let bytes: Vec<u8> = data.iter().flat_map(|u| u.to_le_bytes()).collect();
    let result = unsafe { RegSetValueExW(key, PCWSTR(name.as_ptr()), None, REG_SZ, Some(&bytes)) };
    let _ = unsafe { RegCloseKey(key) };
    result == ERROR_SUCCESS
}

fn delete_registry() -> bool {
    let Some(key) = open(windows::Win32::System::Registry::KEY_SET_VALUE) else {
        return false;
    };
    let name = wide(VALUE);
    let result = unsafe { RegDeleteValueW(key, PCWSTR(name.as_ptr())) };
    let _ = unsafe { RegCloseKey(key) };
    result == ERROR_SUCCESS || result == ERROR_FILE_NOT_FOUND
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_absent_is_none() {
        assert_eq!(get(|| None), None);
    }

    #[test]
    fn load_each_colour() {
        for (i, c) in crate::COLOURS.iter().enumerate() {
            assert_eq!(get(|| Some(c.to_string())), Some(i));
        }
    }

    #[test]
    fn load_is_case_and_whitespace_insensitive() {
        assert_eq!(get(|| Some("  Pink ".to_string())), Some(1));
        assert_eq!(get(|| Some("brown".to_string())), Some(2));
    }

    #[test]
    fn load_garbage_is_none() {
        assert_eq!(get(|| Some("mauve".to_string())), None);
        assert_eq!(get(|| Some("".to_string())), None);
        assert_eq!(get(|| Some("   ".to_string())), None);
        assert_eq!(get(|| Some("0".to_string())), None);
    }

    #[test]
    fn store_none_deletes() {
        let mut deleted = false;
        set(
            None,
            |_| true,
            || {
                deleted = true;
                true
            },
        );
        assert!(deleted);
    }

    #[test]
    fn store_some_writes_the_colour_name() {
        let mut written: Option<String> = None;
        set(
            Some(1),
            |v| {
                written = Some(v.to_string());
                true
            },
            || false,
        );
        assert_eq!(written.as_deref(), Some("pink"));
    }

    #[test]
    fn round_trip_through_a_fake_store() {
        let mut cell: Option<String> = None;
        set(
            Some(2),
            |v| {
                cell = Some(v.to_string());
                true
            },
            || false,
        );
        assert_eq!(get(|| cell.clone()), Some(2));
        set(
            None,
            |_| true,
            || {
                cell = None;
                true
            },
        );
        assert_eq!(get(|| cell.clone()), None);
    }

    #[test]
    fn store_out_of_range_is_noop() {
        let mut called = false;
        set(
            Some(42),
            |_| {
                called = true;
                true
            },
            || false,
        );
        assert!(!called);
    }
}
