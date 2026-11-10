//! The website's log text as lines: `<t_ms> <switch> <bytes>\n` per write,
//! then, if the 64 KiB cap was hit, `log full: N later writes dropped`.
//! Only LF and CR are escaped (`\n`, `\r`), so a raw LF always ends a line.

const LOG_FULL_PREFIX: &[u8] = b"log full: ";
const LOG_FULL_SUFFIX: &[u8] = b" later writes dropped";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// `raw_bytes` is what the cap counted: the stored bytes, a CR or LF
    /// escape counting one.
    Write { t_ms: u32, switch: u32, raw_bytes: usize },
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

/// A write's bytes as the cap counts them, without decoding records.
fn raw_len(body: &[u8]) -> usize {
    let mut at = 0;
    let mut raw = 0;
    while at < body.len() {
        let (len, step) = match (body[at], body.get(at + 1)) {
            (b'\\', Some(b'n' | b'r')) => (1, 2),
            (b'\\', Some(b'\\')) => (2, 2),
            _ => (1, 1),
        };
        raw += len;
        at += step;
    }
    raw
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
            Ok(Line::Write { t_ms, switch, raw_bytes: raw_len(body) })
        })
        .collect()
}
