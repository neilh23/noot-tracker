//! Works out the version of the program from the tag of its source in git.

use std::path::Path;
use std::process::Command;

fn main() {
    // At the tag 0.0.1 this is "0.0.1", and three commits after it "0.0.1-3-g1a2b3c4".
    // Changes that are not committed do not show in it. Source that is not in git has the
    // version of the package.
    let said = Command::new("git").args(["describe", "--tags", "--always"]).output();
    let version = match said {
        Ok(said) if said.status.success() => String::from_utf8_lossy(&said.stdout).trim().to_string(),
        _ => std::env::var("CARGO_PKG_VERSION").unwrap(),
    };
    println!("cargo::rustc-env=NOOT_VERSION={version}");
    // A commit and a tag change these. A path that is not there would run this every time.
    println!("cargo::rerun-if-changed=build.rs");
    let git = Path::new("../../.git");
    for changes in ["HEAD", "packed-refs", "refs/heads", "refs/tags"].map(|name| git.join(name)) {
        if changes.exists() {
            println!("cargo::rerun-if-changed={}", changes.display());
        }
    }
}
