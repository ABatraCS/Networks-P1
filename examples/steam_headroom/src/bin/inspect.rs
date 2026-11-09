fn main() {
    let path = std::env::args().nth(1).unwrap();
    let log = std::fs::read(path).unwrap();
    println!("{:#?}", steam_headroom::analyze(&log));
}
