//! `a4_export_audit --rules` dumps the export exception rules with metadata.
#[allow(dead_code)]
#[path = "../examples/a4_switch/src/policy_rules.rs"]
mod policy_rules;

use serde_json::Value;
use std::io::Write;
use std::process::{Command, Stdio};

fn run_audit(args: &[&str], stdin_text: &str) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_a4_export_audit"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn a4_export_audit");
    child.stdin.take().unwrap().write_all(stdin_text.as_bytes()).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "a4_export_audit {args:?} failed");
    serde_json::from_slice(&output.stdout).expect("stdout is only JSON")
}

const META_KEYS: [&str; 6] = ["id", "kind", "our_as", "world", "also_fires_in", "partner_as"];

#[test]
fn rules_flag_dumps_every_rule_with_meta() {
    let rules = run_audit(&["--rules"], "");
    let rules = rules.as_array().expect("array");
    assert_eq!(rules.len(), policy_rules::LOCAL_ONLY_NEIGHBOURS.len() + policy_rules::PEER_SWAP_EXPORTS.len());
    for rule in rules {
        for key in META_KEYS.iter().chain(&["partner_team", "needs_label"]) {
            assert!(rule.get(key).is_some(), "{rule} lacks {key}");
        }
        let (present, absent): (&[&str], &[&str]) = match rule["kind"].as_str().expect("kind is a string") {
            "local_only" => (&["neighbour"], &["to", "dests"]),
            "peer_swap" => (&["to", "dests"], &["neighbour"]),
            other => panic!("unknown kind {other} in {rule}"),
        };
        assert!(present.iter().all(|key| rule.get(key).is_some()), "{rule} lacks one of {present:?}");
        assert!(absent.iter().all(|key| rule.get(key).is_none()), "{rule} has one of {absent:?}");
    }
}

#[test]
fn unknown_argument_fails_and_names_it() {
    let output = Command::new(env!("CARGO_BIN_EXE_a4_export_audit"))
        .arg("--rule")
        .stdin(Stdio::null())
        .output()
        .expect("spawn a4_export_audit");
    assert!(!output.status.success(), "unknown argument must exit non-zero");
    assert!(String::from_utf8_lossy(&output.stderr).contains("--rule"));
}

#[test]
fn stdin_mode_unchanged() {
    let output = run_audit(&[], "[]");
    assert_eq!(output["results"], serde_json::json!([]));
    assert!(output.get("policy_source").is_some() && output.get("rules_source").is_some());
}
