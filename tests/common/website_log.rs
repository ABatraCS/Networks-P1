//! The game website's log as of the 2026-11-10 18:04 downloads (V4). Shared
//! by path: the volume test and the decoder's tests both include it, each
//! using part of it, hence the dead-code allowance where it is included.
//! Per write: a line `<t_ms> <switch> <payload>\n`. Every payload byte is
//! escaped like Python repr: printable ASCII as is, except `\\`; tab, LF, CR
//! as `\t`, `\n`, `\r`; any other byte as `\xNN`. The cap counts our raw
//! payload bytes (measured 2026-11-10: 65,535 kept, 69,541 escaped), not the
//! escapes or the line prefix. A write that does not fit is dropped whole,
//! and a final `log full: N later writes dropped` line says how many.

pub const CAP_BYTES: usize = 65_536;

/// Our bytes as the website stores them.
pub fn escape(bytes: &[u8]) -> Vec<u8> {
    bytes
        .iter()
        .flat_map(|&b| match b {
            b'\\' => b"\\\\".to_vec(),
            b'\t' => b"\\t".to_vec(),
            b'\n' => b"\\n".to_vec(),
            b'\r' => b"\\r".to_vec(),
            0x20..=0x7e => vec![b],
            b => format!("\\x{b:02x}").into_bytes(),
        })
        .collect()
}

/// One write as the website stores it.
pub fn line(t_ms: u64, switch: u32, bytes: &[u8]) -> Vec<u8> {
    [format!("{t_ms} {switch} ").into_bytes(), escape(bytes), b"\n".to_vec()].concat()
}

/// An AS's log under the cap, shared by all its switches.
pub struct Website {
    cap: usize,
    raw_bytes: usize,
    dropped: u64,
    text: Vec<u8>,
}

impl Website {
    pub fn new(cap: usize) -> Self {
        Self { cap, raw_bytes: 0, dropped: 0, text: Vec::new() }
    }

    pub fn write(&mut self, t_ms: u64, switch: u32, bytes: &[u8]) {
        if self.raw_bytes + bytes.len() > self.cap {
            self.dropped += 1;
            return;
        }
        self.raw_bytes += bytes.len();
        self.text.extend(format!("{t_ms} {switch} ").bytes().chain(escape(bytes)).chain(*b"\n"));
    }

    /// Raw payload bytes kept so far.
    pub fn raw_bytes(&self) -> usize {
        self.raw_bytes
    }

    /// The downloaded text, with the end marker if anything was dropped.
    pub fn finish(mut self) -> Vec<u8> {
        if self.dropped > 0 {
            self.text.extend(format!("log full: {} later writes dropped\n", self.dropped).bytes());
        }
        self.text
    }
}
