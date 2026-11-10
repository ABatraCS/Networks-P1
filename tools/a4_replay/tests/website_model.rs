//! The test model of the website's log (tests/common/website_log.rs) against
//! the measured behaviour it stands for.
#[path = "../../../tests/common/website_log.rs"]
#[allow(dead_code)]
mod website_log;
use website_log::{line, Website};

#[test]
fn lf_and_cr_are_escaped_and_a_backslash_is_stored_raw() {
    assert_eq!(line(5, 12, &[1, b'\n', b'\r', b'\\', b't']), b"5 12 \x01\\n\\r\\t\n".to_vec());
}

#[test]
fn a_write_that_does_not_fit_is_dropped_whole_but_a_smaller_later_one_is_kept() {
    let mut website = Website::new(10);
    website.write(1, 11, &[1; 6]);
    website.write(2, 11, &[2; 6]);
    website.write(3, 12, &[3; 4]);
    assert_eq!(website.raw_bytes(), 10);
    let text = website.finish();
    assert_eq!(
        text,
        [line(1, 11, &[1; 6]), line(3, 12, &[3; 4]), b"log full: 1 later writes dropped\n".to_vec()].concat()
    );
}

#[test]
fn escapes_and_prefixes_do_not_count_against_the_cap() {
    let mut website = Website::new(4);
    website.write(99_999, 14, &[13, 10, 13, 10]);
    assert_eq!(website.finish(), line(99_999, 14, &[13, 10, 13, 10]));
}

#[test]
fn a_log_that_never_filled_has_no_end_marker() {
    let mut website = Website::new(10);
    website.write(1, 11, &[1]);
    assert_eq!(website.finish(), line(1, 11, &[1]));
}
