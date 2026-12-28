#![cfg_attr(windows, windows_subsystem = "windows")]
mod address;
#[cfg(target_os = "linux")]
mod ffi;
mod frequent;
#[cfg(target_os = "linux")]
mod linux;
mod theme;
#[cfg(windows)]
mod win;

#[cfg(target_os = "linux")]
fn main() {
    linux::run();
}

#[cfg(windows)]
fn main() {
    win::run();
}
