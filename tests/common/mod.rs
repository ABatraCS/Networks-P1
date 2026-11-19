//! Helpers shared by the settlement tests.

use std::collections::BTreeMap;
use std::process::Command;
use std::sync::{Mutex, OnceLock};

/// Template `name`, built once.
pub fn template(name: &str) -> Vec<u8> {
    static BUILT: OnceLock<Mutex<BTreeMap<String, Vec<u8>>>> = OnceLock::new();
    let mut built = BUILT.get_or_init(Default::default).lock().unwrap();
    built
        .entry(name.to_string())
        .or_insert_with(|| {
            let dir = format!("{}/examples/agreements/{name}", env!("CARGO_MANIFEST_DIR"));
            let mut cmd = Command::new(env!("CARGO"));
            for (k, _) in std::env::vars() {
                if k.starts_with("CARGO_") {
                    cmd.env_remove(k);
                }
            }
            let status = cmd
                .args(["build", "--release", "--target", "wasm32-unknown-unknown"])
                .args(["--manifest-path", &format!("{dir}/Cargo.toml"), "--target-dir", &format!("{dir}/target")])
                .status()
                .expect("cargo build of a settlement template");
            assert!(status.success(), "template {name} did not build");
            let path = format!("{dir}/target/wasm32-unknown-unknown/release/agreement_{name}.wasm");
            std::fs::read(&path).unwrap_or_else(|e| panic!("read {path}: {e}"))
        })
        .clone()
}
