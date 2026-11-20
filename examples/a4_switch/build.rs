//! Turns `signed.txt` into the tables `policy_rules::SIGNED` holds.
//! A bad list fails the build (see src/signed_list.rs).
#[path = "src/signed_list.rs"]
mod signed_list;

fn main() {
    let manifest = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=src/signed_list.rs");
    signed_list::generate(&manifest.join("../.."), &out);
}
