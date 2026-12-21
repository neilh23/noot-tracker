fn main() {
    println!("cargo::rerun-if-changed=src/guard.c");
    // The guard is made of signals, as Linux has them.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        cc::Build::new().file("src/guard.c").compile("noot_guard");
    }
}
