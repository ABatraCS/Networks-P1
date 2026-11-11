//! The test model of the website's log (tests/common/website_log.rs) against
//! the measured behaviour it stands for.
#[path = "../../../tests/common/website_log.rs"]
#[allow(dead_code)]
mod website_log;
use website_log::{line, Website};

#[test]
fn bytes_are_escaped_like_python_repr() {
    let bytes = [b'A', b' ', b'~', b'\\', b'\t', b'\n', b'\r', 1, 0x7f, 0x80, 0xff];
    assert_eq!(line(5, 12, &bytes), b"5 12 A ~\\\\\\t\\n\\r\\x01\\x7f\\x80\\xff\n".to_vec());
}

#[test]
fn a_write_that_does_not_fit_is_dropped_whole_but_a_smaller_later_one_is_kept() {
    let mut website = Website::new(10);
    website.write(1, 11, b"aaaaaa");
    website.write(2, 11, b"bbbbbb");
    website.write(3, 12, b"cccc");
    assert_eq!(website.raw_bytes(), 10);
    let text = website.finish();
    assert_eq!(
        text,
        [line(1, 11, b"aaaaaa"), line(3, 12, b"cccc"), b"log full: 1 later writes dropped\n".to_vec()].concat()
    );
}

#[test]
fn the_cap_counts_raw_payload_bytes_not_the_escapes_or_the_line_prefix() {
    let mut website = Website::new(4);
    website.write(99_999, 14, &[1, 2]);
    website.write(99_999, 14, &[0xff, 0x80]);
    website.write(99_999, 14, b"a");
    assert_eq!(website.raw_bytes(), 4);
    assert_eq!(
        website.finish(),
        [line(99_999, 14, &[1, 2]), line(99_999, 14, &[0xff, 0x80]), b"log full: 1 later writes dropped\n".to_vec()].concat()
    );
}

#[test]
fn a_log_that_never_filled_has_no_end_marker() {
    let mut website = Website::new(10);
    website.write(1, 11, &[1]);
    assert_eq!(website.finish(), line(1, 11, &[1]));
}
