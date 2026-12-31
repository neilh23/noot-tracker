fn main() {
    println!("cargo::rerun-if-changed=src/guard.c");
    println!("cargo::rerun-if-changed=bridge32");
    match std::env::var("CARGO_CFG_TARGET_OS").as_deref() {
        // The guard is made of signals, as Linux has them.
        Ok("linux") => cc::Build::new().file("src/guard.c").compile("noot_guard"),
        Ok("windows") if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") => bridge32(),
        _ => {}
    }
}

/// A 32-bit plugin for the tests of the bridge, with the old name `main`.
fn test_plugin(compiler: &cc::Tool, out: &std::path::Path) {
    println!("cargo::rerun-if-changed=tests/vst2_32.c");
    let library = out.join("test32.dll");
    let status = compiler
        .to_command()
        .args(["/LD", "tests/vst2_32.c"])
        .arg(format!("/Fo{}", out.join("test32.obj").display()))
        .arg(format!("/Fe{}", library.display()))
        .args(["/link", "/EXPORT:main=old_main"])
        .status()
        .expect("the compiler runs");
    assert!(status.success(), "the 32-bit test plugin did not build");
    println!("cargo::rustc-env=NOOT_TEST_VST2_32={}", library.display());
    println!("cargo::rustc-env=NOOT_TEST_BRIDGE={}", out.join("vst2-bridge32.exe").display());
}

/// The bridge for 32-bit VST2 plugins is a 32-bit program, and is put beside the one that is
/// built. Linux runs the one that Windows built, with Wine.
fn bridge32() {
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let program = out.join("vst2-bridge32.exe");
    let compiler =
        cc::Build::new().target("i686-pc-windows-msvc").opt_level(2).static_crt(true).debug(false).get_compiler();
    test_plugin(&compiler, &out);
    let status = compiler
        .to_command()
        .arg("bridge32/bridge32.c")
        .arg(format!("/Fo{}", out.join("bridge32.obj").display()))
        .arg(format!("/Fe{}", program.display()))
        .args(["/link", "/SUBSYSTEM:WINDOWS", "/ENTRY:wmainCRTStartup"])
        .args(["user32.lib", "ole32.lib", "ws2_32.lib"])
        .status()
        .expect("the compiler runs");
    assert!(status.success(), "the 32-bit bridge did not build");
    // The folder of the profile is the one that has `build`, however deep this is in it.
    let profile = out.ancestors().find(|folder| folder.ends_with("build")).and_then(|build| build.parent()).unwrap();
    std::fs::copy(&program, profile.join("vst2-bridge32.exe")).unwrap();
}
