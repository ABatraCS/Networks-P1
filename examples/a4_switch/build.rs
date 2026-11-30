//! Turns `signed.txt` into the tables `policy_rules::SIGNED` holds, and
//! `cache_access.txt` into `cache_gate::BLOCKED`.
//! A bad list fails the build (see src/signed_list.rs, src/cache_access.rs).
#[path = "src/signed_list.rs"]
mod signed_list;
#[path = "src/cache_access.rs"]
mod cache_access;

fn main() {
    let manifest = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=src/signed_list.rs");
    println!("cargo:rerun-if-changed=src/cache_access.rs");
    signed_list::generate(&manifest.join("../.."), &out);
    cache_access::generate(&manifest, &out);
}
