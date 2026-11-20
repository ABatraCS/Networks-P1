//! `a4_export_audit` includes the switch's policy source, which needs the
//! signed-buyer tables; generate them exactly as examples/a4_switch/build.rs does.
#[path = "examples/a4_switch/src/signed_list.rs"]
mod signed_list;

fn main() {
    let manifest = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=examples/a4_switch/src/signed_list.rs");
    signed_list::generate(&manifest, &out);
}
