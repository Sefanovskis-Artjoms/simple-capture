//! Register / unregister Run-key autostart (Task Manager → Startup).

use std::path::PathBuf;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ, REG_VALUE_TYPE,
};

const RUN_SUBKEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const VALUE_NAME: PCWSTR = w!("simple-capture");

fn current_exe_path() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|e| format!("current exe: {e}"))
}

fn quoted_command(exe: &PathBuf) -> String {
    format!("\"{}\"", exe.display())
}

fn open_run_key(access: windows::Win32::System::Registry::REG_SAM_FLAGS) -> Result<HKEY, String> {
    let mut key = HKEY::default();
    let status =
        unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, RUN_SUBKEY, Some(0), access, &mut key) };
    if status != ERROR_SUCCESS {
        return Err(format!("RegOpenKeyExW failed: {status:?}"));
    }
    Ok(key)
}

/// Whether the Run value currently exists.
#[allow(dead_code)]
pub fn is_enabled() -> bool {
    let Ok(key) = open_run_key(KEY_READ) else {
        return false;
    };
    let mut ty = REG_VALUE_TYPE::default();
    let mut size = 0u32;
    let status = unsafe {
        RegQueryValueExW(
            key,
            VALUE_NAME,
            None,
            Some(&mut ty),
            None,
            Some(&mut size),
        )
    };
    unsafe {
        let _ = RegCloseKey(key);
    }
    status == ERROR_SUCCESS
}

/// Create or remove the HKCU Run entry for this executable.
pub fn set_enabled(enabled: bool) -> Result<(), String> {
    if enabled {
        enable()
    } else {
        disable()
    }
}

fn enable() -> Result<(), String> {
    let exe = current_exe_path()?;
    let command = quoted_command(&exe);
    let wide: Vec<u16> = command.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = wide.len() * std::mem::size_of::<u16>();
    let data = unsafe { std::slice::from_raw_parts(wide.as_ptr() as *const u8, bytes) };

    let key = open_run_key(KEY_SET_VALUE)?;
    let status = unsafe { RegSetValueExW(key, VALUE_NAME, Some(0), REG_SZ, Some(data)) };
    unsafe {
        let _ = RegCloseKey(key);
    }
    if status != ERROR_SUCCESS {
        return Err(format!("RegSetValueExW failed: {status:?}"));
    }
    Ok(())
}

fn disable() -> Result<(), String> {
    let key = open_run_key(KEY_SET_VALUE)?;
    let status = unsafe { RegDeleteValueW(key, VALUE_NAME) };
    unsafe {
        let _ = RegCloseKey(key);
    }
    if status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    Err(format!("RegDeleteValueW failed: {status:?}"))
}
