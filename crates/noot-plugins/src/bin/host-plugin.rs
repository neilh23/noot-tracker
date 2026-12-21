//! Hosts one plugin for the tests, as `noottracker --host-plugin` does.

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    noot_plugins::bridge::host(args[2].as_ref(), &args[3])
}
