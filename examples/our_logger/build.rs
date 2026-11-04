// Compile TinyVM assembly on the build host, not inside the switch's fuel budget.
#[path = "src/lib.rs"]
#[allow(dead_code)]
mod logger;
pub use logger::*;
use switch_program_sdk::{Customer, wire};
fn main() {
    println!("cargo:rerun-if-changed=src");
    let mut data = Vec::new();
    let mut offsets = vec![0u32];
    for count in 0..=255 {
        let customers: Vec<_> = (0..count)
            .map(|i| Customer {
                prefix_addr: 0x0a000000 + (i << 8),
                prefix_len: 24,
                cca: wire::CcaW::Withheld,
                ask_bps: None,
            })
            .collect();
        let (_, setup) = logger::OurLogger::new(0, vec![], &customers);
        data.extend(
            switch_program_sdk::__export::postcard::to_allocvec(&setup.into_wire().program)
                .unwrap(),
        );
        offsets.push(data.len() as u32);
    }
    let root = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(root.join("programs.bin"), data).unwrap();
    std::fs::write(root.join("program_offsets.rs"), format!("{:?}", offsets)).unwrap();
}
