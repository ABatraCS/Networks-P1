//! The website's log text as lines: `<t_ms> <switch> <payload>\n` per write,
//! then, if the 64 KiB cap was hit, `log full: N later writes dropped`.
//! Every payload byte is escaped like Python repr (printable ASCII as is,
//! `\\`, `\t`, `\n`, `\r`, else `\xNN` in lowercase hex), so a raw LF always
//! ends a line.

const LOG_FULL_PREFIX: &[u8] = b"log full: ";
const LOG_FULL_SUFFIX: &[u8] = b" later writes dropped";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// `raw_bytes`: our bytes, escapes undone. `escaped_bytes`: the payload
    /// text as downloaded. Which of the two the cap counts is not settled.
    Write { t_ms: u32, switch: u32, raw_bytes: usize, escaped_bytes: usize },
    LogFull { dropped: u64 },
}

/// The end marker at the start of `text`, if one is there: the number of
/// dropped writes and the bytes the line takes with its newline. A line that
/// starts like the marker but is not one is an error.
pub fn log_full(text: &[u8]) -> Option<Result<(u64, usize), String>> {
    let rest = text.strip_prefix(LOG_FULL_PREFIX)?;
    let digits = rest.iter().take_while(|b| b.is_ascii_digit()).count();
    let parsed = std::str::from_utf8(&rest[..digits])
        .ok()
        .and_then(|d| d.parse::<u64>().ok())
        .filter(|_| rest[digits..].starts_with(LOG_FULL_SUFFIX));
    let Some(dropped) = parsed else {
        return Some(Err("malformed `log full:` line".into()));
    };
    let mut used = LOG_FULL_PREFIX.len() + digits + LOG_FULL_SUFFIX.len();
    if text.get(used) == Some(&b'\n') {
        used += 1;
    }
    Some(Ok((dropped, used)))
}

/// Why a byte could not be read: the text ended inside it, or it is not
/// a valid escape. `Bad` carries a message naming the byte offset.
#[derive(Debug, PartialEq, Eq)]
pub enum Unescape {
    End,
    Bad(String),
}

fn hex_digit(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        _ => None,
    }
}

/// The byte whose text starts at `at`, and where the next one starts.
pub fn byte_at(text: &[u8], at: usize) -> Result<(u8, usize), Unescape> {
    let bad = |why: String| Err(Unescape::Bad(format!("offset {at}: {why}")));
    let b = *text.get(at).ok_or(Unescape::End)?;
    if b >= 0x80 {
        return bad(format!("byte 0x{b:02x} is not ours; the website escapes bytes of 0x80 and up as \\xNN"));
    }
    if b != b'\\' {
        return Ok((b, at + 1));
    }
    match *text.get(at + 1).ok_or(Unescape::End)? {
        b'\\' => Ok((b'\\', at + 2)),
        b't' => Ok((b'\t', at + 2)),
        b'n' => Ok((b'\n', at + 2)),
        b'r' => Ok((b'\r', at + 2)),
        b'\n' => bad("lone backslash at the end of the line".into()),
        b'x' => {
            let (Some(&high), Some(&low)) = (text.get(at + 2), text.get(at + 3)) else {
                // A short escape before the line's end is wrong; at the end of the text it is a cut.
                return match text.get(at + 2..).is_some_and(|rest| rest.contains(&b'\n')) {
                    true => bad("`\\x` needs two lowercase hex digits".into()),
                    false => Err(Unescape::End),
                };
            };
            match (hex_digit(high), hex_digit(low)) {
                (Some(high), Some(low)) => Ok((high << 4 | low, at + 4)),
                _ => bad(format!("`\\x` needs two lowercase hex digits, found `{}`", String::from_utf8_lossy(&text[at + 2..at + 4]).escape_debug())),
            }
        }
        other => bad(format!("unknown escape `\\{}`", other as char)),
    }
}

/// The text the website stores for one byte of ours.
pub fn escape_byte(byte: u8) -> Vec<u8> {
    match byte {
        b'\\' => b"\\\\".to_vec(),
        b'\t' => b"\\t".to_vec(),
        b'\n' => b"\\n".to_vec(),
        b'\r' => b"\\r".to_vec(),
        0x20..=0x7e => vec![byte],
        _ => format!("\\x{byte:02x}").into_bytes(),
    }
}

/// Payload bytes of every complete write line: ours (escapes undone; the
/// upper-half bytes the website may have replaced count one each, as does
/// a U+FFFD) and the text as stored. Prefixes and the end marker are not counted.
pub fn payload_totals(text: &[u8]) -> (usize, usize) {
    let (mut raw, mut escaped) = (0, 0);
    for line in text.split_inclusive(|&b| b == b'\n').filter(|l| l.ends_with(b"\n")) {
        let line = &line[..line.len() - 1];
        if log_full(line).is_some() {
            continue;
        }
        let Ok((_, rest)) = number(line, 0).and_then(|(_, rest)| number(rest, 0)) else { continue };
        escaped += rest.len();
        let mut at = 0;
        while at < rest.len() {
            at = match byte_at(rest, at) {
                Ok((_, next)) => next,
                Err(_) if rest[at..].starts_with(&[0xef, 0xbf, 0xbd]) => at + 3,
                Err(_) => at + 1,
            };
            raw += 1;
        }
    }
    (raw, escaped)
}

/// A payload's bytes and the text length, without decoding records.
fn payload(body: &[u8]) -> Result<Vec<u8>, String> {
    let mut at = 0;
    let mut bytes = Vec::new();
    while at < body.len() {
        let (byte, next) = byte_at(body, at).map_err(|e| match e {
            Unescape::End => format!("offset {at}: the payload ends inside an escape"),
            Unescape::Bad(why) => why,
        })?;
        bytes.push(byte);
        at = next;
    }
    Ok(bytes)
}

fn number(text: &[u8], line_no: usize) -> Result<(u32, &[u8]), String> {
    let digits = text.iter().take_while(|b| b.is_ascii_digit()).count();
    let n = std::str::from_utf8(&text[..digits])
        .ok()
        .and_then(|d| d.parse().ok())
        .ok_or_else(|| format!("line {line_no}: expected `<t_ms> <switch> <bytes>`"))?;
    match text.get(digits) {
        Some(b' ') => Ok((n, &text[digits + 1..])),
        _ => Err(format!("line {line_no}: expected a space after the number")),
    }
}

/// Splits the text into lines; every line must end with LF.
pub fn frame(text: &[u8]) -> Result<Vec<Line>, String> {
    let mut lines = text.split(|&b| b == b'\n').collect::<Vec<_>>();
    match lines.pop() {
        Some([]) => {}
        _ => return Err("the text does not end with a newline".into()),
    }
    lines
        .into_iter()
        .enumerate()
        .map(|(i, line)| {
            let line_no = i + 1;
            if let Some(marker) = log_full(line) {
                return marker.map(|(dropped, _)| Line::LogFull { dropped }).map_err(|e| format!("line {line_no}: {e}"));
            }
            let (t_ms, rest) = number(line, line_no)?;
            let (switch, body) = number(rest, line_no)?;
            let bytes = payload(body).map_err(|e| format!("line {line_no}: {e}"))?;
            Ok(Line::Write { t_ms, switch, raw_bytes: bytes.len(), escaped_bytes: body.len() })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_write_counts_its_bytes_both_unescaped_and_as_text() {
        let lines = frame(b"7 12 a\\\\\\t\\x00\\xff\n").unwrap();
        assert_eq!(lines, vec![Line::Write { t_ms: 7, switch: 12, raw_bytes: 5, escaped_bytes: 13 }]);
    }

    #[test]
    fn payload_totals_count_raw_and_escaped_bytes_of_complete_lines_only() {
        let text = b"7 12 a\\\\\\t\\x00\n8 13 \xef\xbf\xbd\n9 13 abc\nlog full: 2 later writes dropped\n10 11 cut";
        // a, backslash, tab, NUL = 4 raw / 1+2+2+4 = 9 escaped; U+FFFD = 1 / 3; abc = 3 / 3.
        assert_eq!(payload_totals(text), (8, 15));
    }

    #[test]
    fn a_bad_escape_in_a_write_is_an_error_naming_the_line() {
        for bad in [&b"1 11 \\q\n"[..], b"1 11 \\x0G\n", b"1 11 \\\n", b"1 11 \\x4\n"] {
            let err = frame(bad).unwrap_err();
            assert!(err.contains("line 1") && err.contains("offset 0"), "{bad:?}: {err}");
        }
    }

    #[test]
    fn a_byte_of_0x80_or_more_is_never_valid_text() {
        assert!(matches!(byte_at(&[0xef], 0), Err(Unescape::Bad(why)) if why.contains("0xef")));
    }

    #[test]
    fn the_end_of_the_text_inside_an_escape_is_not_a_bad_escape() {
        for cut in [&b"\\"[..], b"\\x", b"\\x4"] {
            assert_eq!(byte_at(cut, 0), Err(Unescape::End), "{cut:?}");
        }
    }
}
