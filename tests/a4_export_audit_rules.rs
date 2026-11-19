//! `a4_export_audit --rules` dumps the export exception rules with metadata.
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

#[test]
fn rules_flag_dumps_every_rule_with_meta() {
    let rules = run_audit(&["--rules"], "");
    let rules = rules.as_array().expect("array");
    assert_eq!(rules.len(), 6);
    let find = |id: &str| rules.iter().find(|rule| rule["id"] == id).unwrap_or_else(|| panic!("{id} missing"));
    let swap = find("W4-EXPORT-001");
    assert_eq!(swap["kind"], "peer_swap");
    assert_eq!(swap["to"], serde_json::json!([18]));
    assert_eq!(swap["also_fires_in"], serde_json::json!([3]));
    assert!(swap.get("neighbour").is_none());
    let local = find("W2-EXPORT-002");
    assert_eq!(local["kind"], "local_only");
    assert_eq!(local["neighbour"], 14);
    assert!(local.get("to").is_none() && local.get("dests").is_none());
}

#[test]
fn stdin_mode_unchanged() {
    let output = run_audit(&[], "[]");
    assert_eq!(output["results"], serde_json::json!([]));
    assert!(output.get("policy_source").is_some() && output.get("rules_source").is_some());
}
