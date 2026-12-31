//! Hosts one plugin for a program. The tests use it as `noottracker --host-plugin` is used.
//! Built for Windows, it is the program that Wine runs for the Linux program, to host a
//! plugin for Windows.
#![windows_subsystem = "windows"]

fn main() -> std::process::ExitCode {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    noot_plugins::bridge::as_host(&args)
}
