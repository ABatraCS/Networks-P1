fn main() {
    let mut args = std::env::args().skip(1).peekable();
    let legacy = args.peek().is_some_and(|a| a == "--legacy");
    if legacy {
        args.next();
    }
    if args.peek().is_some_and(|a| a == "--focused") {
        args.next();
    }
    for path in args {
        let b = std::fs::read(&path).unwrap();
        if legacy {
            #[cfg(feature = "legacy")]
            {
                let (_, n) = our_logger::Record::decode_with_bytes_read(&b);
                assert_eq!(n, b.len());
                println!("legacy {} {}", path, wireloss::legacy::detect(&b));
                continue;
            }
            #[cfg(not(feature = "legacy"))]
            panic!("build with --features legacy");
        }
        let rows = wireloss::Snapshot::decode(&b).expect("invalid direct-counter log");
        assert!(b.len() < 24576);
        assert!(!rows.is_empty() && rows.iter().all(|r| !r.invalid));
        if let Some(intervals) = wireloss::analyze(&b) {
            for r in intervals {
                eprintln!(
                    "{}->{} {}..{} offered={} received={} drops={} loss={:.3}%",
                    r.from,
                    23 - r.from,
                    r.start,
                    r.stop,
                    r.offered,
                    r.received,
                    r.drops,
                    100.0 * r.missing as f64 / r.offered.max(1) as f64
                );
            }
        }
        println!("{} {}", path, wireloss::detect(&b));
    }
}
