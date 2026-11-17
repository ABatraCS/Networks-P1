//! Export observed packet paths and link truth without inferring remote outcomes.
//! JSONL uses the simulator's serde LogFrame shape, followed by one summary row.
use clap::Parser;
use competitive_net_sim::sim_log::schema::{LogEvent, LogFrame};
use competitive_net_sim::sim_log::writer::{decode_all, for_each_frame};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

#[derive(Parser)]
struct Args {
    #[arg(long)]
    replay: PathBuf,
    /// Output JSONL file, published only after the entire replay decodes.
    #[arg(long)]
    out: PathBuf,
}

// for_each_frame deliberately omits the header and accepts a partial final
// length prefix. Preflight every frame boundary so our summary means complete.
fn preflight(path: &Path) -> Result<(LogFrame, u64, u64), String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let bytes = file.metadata().map_err(|e| e.to_string())?.len();
    let mut rd = BufReader::new(file);
    let (mut offset, mut count, mut header) = (0u64, 0u64, None);
    while offset < bytes {
        if bytes - offset < 4 {
            return Err(format!("truncated frame length at byte {offset}"));
        }
        let mut prefix = [0; 4];
        rd.read_exact(&mut prefix).map_err(|e| e.to_string())?;
        let len = u32::from_le_bytes(prefix) as u64;
        if len == 0 || len > bytes - offset - 4 {
            return Err(format!("invalid/truncated frame at byte {offset}"));
        }
        if count == 0 {
            if len > 1024 {
                return Err("oversized header frame".into());
            }
            let mut frame = prefix.to_vec();
            frame.resize(4 + len as usize, 0);
            rd.read_exact(&mut frame[4..]).map_err(|e| e.to_string())?;
            header = Some(decode_all(&frame).map_err(|e| format!("{e:?}"))?.remove(0));
        } else {
            rd.seek(SeekFrom::Current(len as i64))
                .map_err(|e| e.to_string())?;
        }
        offset += 4 + len;
        count += 1;
    }
    Ok((header.ok_or("empty replay")?, bytes, count))
}

fn retained(event: &LogEvent) -> Option<&'static str> {
    Some(match event {
        LogEvent::Header { .. } => "Header",
        LogEvent::AppAdded { .. } => "AppAdded",
        LogEvent::SwitchAdded { .. } => "SwitchAdded",
        LogEvent::LinkAdded { .. } => "LinkAdded",
        LogEvent::LinkFailed { .. } => "LinkFailed",
        LogEvent::LinkRestored { .. } => "LinkRestored",
        LogEvent::SwitchFailed { .. } => "SwitchFailed",
        LogEvent::CpuFailed { .. } => "CpuFailed",
        LogEvent::PacketIngress { .. } => "PacketIngress",
        LogEvent::PacketEgress { .. } => "PacketEgress",
        LogEvent::PacketDelivered { .. } => "PacketDelivered",
        LogEvent::PacketDropped { .. } => "PacketDropped",
        LogEvent::DroppedAtPort { .. } => "DroppedAtPort",
        LogEvent::CustomerNamed { .. } => "CustomerNamed",
        // Preserve active policy evidence so intentional Tier-1 drops can be
        // distinguished from unrelated Policy/queue drops in the dashboard.
        LogEvent::ProgramInstalled { .. } => "ProgramInstalled",
        LogEvent::TableEntryInstalled { .. } => "TableEntryInstalled",
        LogEvent::TableEntryDeleted { .. } => "TableEntryDeleted",
        _ => return None,
    })
}

fn export(args: &Args) -> Result<(), String> {
    if args.replay == args.out {
        return Err("output must differ from replay".into());
    }
    let (header, source_bytes, total_frames) = preflight(&args.replay)?;
    let temporary = args
        .out
        .with_extension(format!("jsonl.{}.tmp", std::process::id()));
    let result = (|| -> Result<(), String> {
        let mut out = BufWriter::new(File::create(&temporary).map_err(|e| e.to_string())?);
        serde_json::to_writer(&mut out, &header).map_err(|e| e.to_string())?;
        out.write_all(b"\n").map_err(|e| e.to_string())?;
        let mut counts = BTreeMap::from([("Header", 1u64)]);
        let (mut decoded, mut exported, mut last_at_ns) = (1u64, 1u64, header.at_ns);
        let mut failure = None;
        for_each_frame(&args.replay, |frame| {
            decoded += 1;
            last_at_ns = last_at_ns.max(frame.at_ns);
            let name = retained(&frame.event);
            *counts.entry(name.unwrap_or("Other")).or_default() += 1;
            if name.is_some() && failure.is_none() {
                if let Err(e) = serde_json::to_writer(&mut out, &frame)
                    .map_err(|e| e.to_string())
                    .and_then(|_| out.write_all(b"\n").map_err(|e| e.to_string()))
                {
                    failure = Some(e);
                } else {
                    exported += 1;
                }
            }
        })
        .map_err(|e| format!("decode failed: {e:?}"))?;
        if let Some(e) = failure {
            return Err(e);
        }
        if decoded != total_frames {
            return Err("replay changed during export".into());
        }
        serde_json::to_writer(
            &mut out,
            &serde_json::json!({"summary": {
                "source_bytes": source_bytes, "total_frames": total_frames,
                "exported_frames": exported, "last_at_ns": last_at_ns,
                "event_counts": counts
            }}),
        )
        .map_err(|e| e.to_string())?;
        out.write_all(b"\n").map_err(|e| e.to_string())?;
        out.flush().map_err(|e| e.to_string())?;
        std::fs::rename(&temporary, &args.out).map_err(|e| e.to_string())?;
        eprintln!(
            "exported {exported}/{total_frames} frames to {}",
            args.out.display()
        );
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(temporary);
    }
    result
}

fn main() {
    if let Err(e) = export(&Args::parse()) {
        eprintln!("a4_traffic: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use competitive_net_sim::sim_log::writer::EventLogger;

    fn paths(name: &str) -> (PathBuf, PathBuf) {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base =
            std::env::temp_dir().join(format!("a4-traffic-{name}-{}-{stamp}", std::process::id()));
        (base.with_extension("simlog"), base.with_extension("jsonl"))
    }

    #[test]
    fn keeps_packet_and_outage_evidence_and_full_duration() {
        let (replay, out) = paths("frames");
        {
            let mut log = EventLogger::create(&replay).unwrap();
            log.log(10, LogEvent::LinkFailed { id: 42 });
            log.log(
                11,
                LogEvent::TableEntryDeleted {
                    switch: 1,
                    table: 4,
                    entry_id: 8589934593,
                },
            );
            log.log(
                20,
                LogEvent::PacketEgress {
                    switch: 1,
                    port: 2,
                    link: 42,
                    packet_id: 900,
                    size_bytes: 1500,
                    arrive_at_ns: 30,
                },
            );
            log.log(
                40,
                LogEvent::PacketDelivered {
                    app: 7,
                    packet_id: 900,
                },
            );
            log.log(
                50,
                LogEvent::LinkDeclared {
                    switch: 1,
                    port: 2,
                    up: true,
                },
            );
        }
        export(&Args {
            replay: replay.clone(),
            out: out.clone(),
        })
        .unwrap();
        let rows: Vec<serde_json::Value> = std::fs::read_to_string(&out)
            .unwrap()
            .lines()
            .map(|s| serde_json::from_str(s).unwrap())
            .collect();
        assert_eq!(rows.len(), 6); // Header, four retained frames, summary.
        assert_eq!(
            rows[2]["event"]["TableEntryDeleted"]["entry_id"],
            8589934593u64
        );
        assert_eq!(rows[3]["event"]["PacketEgress"]["packet_id"], 900);
        assert_eq!(rows[5]["summary"]["total_frames"], 6);
        assert_eq!(rows[5]["summary"]["exported_frames"], 5);
        assert_eq!(rows[5]["summary"]["last_at_ns"], 50);
        std::fs::remove_file(replay).unwrap();
        std::fs::remove_file(out).unwrap();
    }

    #[test]
    fn truncated_prefix_cannot_publish_partial_results() {
        let (replay, out) = paths("truncated");
        drop(EventLogger::create(&replay).unwrap());
        std::fs::OpenOptions::new()
            .append(true)
            .open(&replay)
            .unwrap()
            .write_all(&[1, 0])
            .unwrap();
        std::fs::write(&out, "previous valid output").unwrap();
        assert!(
            export(&Args {
                replay: replay.clone(),
                out: out.clone()
            })
            .is_err()
        );
        assert_eq!(
            std::fs::read_to_string(&out).unwrap(),
            "previous valid output"
        );
        std::fs::remove_file(replay).unwrap();
        std::fs::remove_file(out).unwrap();
    }
}
