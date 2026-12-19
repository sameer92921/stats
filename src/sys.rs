//! Low-level macOS helpers for running system commands and reading sysctl values.

use std::ffi::CString;
use std::process::Command;
use std::ptr;

pub fn run_cmd(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    if !output.status.success() && output.stdout.is_empty() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

pub fn sysctl_string(name: &str) -> Option<String> {
    let c_name = CString::new(name).ok()?;
    let mut size: libc::size_t = 0;
    unsafe {
        if libc::sysctlbyname(
            c_name.as_ptr(),
            ptr::null_mut(),
            &mut size,
            ptr::null_mut(),
            0,
        ) != 0
            || size == 0
        {
            return None;
        }
        let mut buf = vec![0u8; size];
        if libc::sysctlbyname(
            c_name.as_ptr(),
            buf.as_mut_ptr() as *mut libc::c_void,
            &mut size,
            ptr::null_mut(),
            0,
        ) != 0
        {
            return None;
        }
        while buf.last() == Some(&0) {
            buf.pop();
        }
        String::from_utf8(buf).ok()
    }
}

pub fn sysctl_u64(name: &str) -> Option<u64> {
    let c_name = CString::new(name).ok()?;
    let mut val: u64 = 0;
    let mut size = std::mem::size_of::<u64>() as libc::size_t;
    unsafe {
        if libc::sysctlbyname(
            c_name.as_ptr(),
            &mut val as *mut u64 as *mut libc::c_void,
            &mut size,
            ptr::null_mut(),
            0,
        ) == 0
        {
            Some(val)
        } else {
            None
        }
    }
}

pub fn sysctl_i32(name: &str) -> Option<i32> {
    let c_name = CString::new(name).ok()?;
    let mut val: i32 = 0;
    let mut size = std::mem::size_of::<i32>() as libc::size_t;
    unsafe {
        if libc::sysctlbyname(
            c_name.as_ptr(),
            &mut val as *mut i32 as *mut libc::c_void,
            &mut size,
            ptr::null_mut(),
            0,
        ) == 0
        {
            Some(val)
        } else {
            None
        }
    }
}

pub fn sysctl_bytes(name: &str) -> Option<Vec<u8>> {
    let c_name = CString::new(name).ok()?;
    let mut size: libc::size_t = 0;
    unsafe {
        if libc::sysctlbyname(
            c_name.as_ptr(),
            ptr::null_mut(),
            &mut size,
            ptr::null_mut(),
            0,
        ) != 0
            || size == 0
        {
            return None;
        }
        let mut buf = vec![0u8; size];
        if libc::sysctlbyname(
            c_name.as_ptr(),
            buf.as_mut_ptr() as *mut libc::c_void,
            &mut size,
            ptr::null_mut(),
            0,
        ) != 0
        {
            return None;
        }
        buf.truncate(size);
        Some(buf)
    }
}

/// Extract an integer value from an ioreg text line like `"CycleCount" = 42`
pub fn parse_ioreg_u64(text: &str, key: &str) -> Option<u64> {
    let needle = format!("\"{}\"", key);
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with(&needle) {
            if let Some((_, rhs)) = trimmed.split_once('=') {
                let val_str = rhs.trim().trim_matches('"');
                if let Ok(v) = val_str.parse::<u64>() {
                    return Some(v);
                }
            }
        }
    }
    None
}

/// Extract a signed integer value from an ioreg text line
pub fn parse_ioreg_i64(text: &str, key: &str) -> Option<i64> {
    let needle = format!("\"{}\"", key);
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with(&needle) {
            if let Some((_, rhs)) = trimmed.split_once('=') {
                let val_str = rhs.trim().trim_matches('"');
                if let Ok(v) = val_str.parse::<i64>() {
                    return Some(v);
                }
                if let Ok(v) = val_str.parse::<u64>() {
                    return Some(v as i64);
                }
            }
        }
    }
    None
}

/// Extract a string value from an ioreg text line like `"DeviceName" = "Apple M3"`
pub fn parse_ioreg_string(text: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\"", key);
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with(&needle) {
            if let Some((_, rhs)) = trimmed.split_once('=') {
                let val = rhs.trim();
                if val.starts_with('"') && val.ends_with('"') && val.len() >= 2 {
                    return Some(val[1..val.len() - 1].to_string());
                }
                return Some(val.to_string());
            }
        }
    }
    None
}

/// Extract a bool value from an ioreg text line like `"IsCharging" = Yes`
pub fn parse_ioreg_bool(text: &str, key: &str) -> Option<bool> {
    let needle = format!("\"{}\"", key);
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with(&needle) {
            if let Some((_, rhs)) = trimmed.split_once('=') {
                let val = rhs.trim().to_ascii_lowercase();
                if val == "yes" || val == "true" || val == "1" {
                    return Some(true);
                }
                if val == "no" || val == "false" || val == "0" {
                    return Some(false);
                }
            }
        }
    }
    None
}
