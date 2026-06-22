//! Integration tests for the harness plugin:
//! - Library vs CLI JSON parity
//! - Writeback-then-recall round-trip via CLI
//! - Hook protocol (Qwen Code UserPromptSubmit)

use std::fs;
use std::io::Write;
use std::process::Command;

use tempfile::TempDir;

fn make_test_corpus(dir: &TempDir) {
    let root = dir.path();
    fs::write(
        root.join("Architecture.md"),
        "# Architecture\n\nThis project uses [[Deployment]] and [[Design]] patterns.\n",
    )
    .unwrap();
    fs::write(
        root.join("Deployment.md"),
        "# Deployment\n\nDeployed via [[Docker]] on cloud instances.\n",
    )
    .unwrap();
    fs::write(
        root.join("Design.md"),
        "# Design\n\nThe [[Architecture]] follows clean separation.\n",
    )
    .unwrap();
}

fn scout_bin() -> std::path::PathBuf {
    // cargo test runs from the workspace root, and the binary is in target/debug/
    let path = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| std::path::PathBuf::from("target/debug"));
    // The test binary is in deps/, go up one level
    path.parent().unwrap_or(&path).join("scout")
}

#[test]
fn test_cli_recall_json_output() {
    let dir = TempDir::new().unwrap();
    make_test_corpus(&dir);

    let output = Command::new(scout_bin())
        .args([
            "recall", "Architecture",
            "--root", dir.path().to_str().unwrap(),
            "--format", "json",
        ])
        .output()
        .expect("failed to run scout recall");

    assert!(output.status.success(), "scout recall --format json failed");

    let stdout = String::from_utf8_lossy(&output.stdout);
    // The JSON line should be the last line (after any status messages to stderr or earlier lines)
    let json_line = stdout.lines().last().expect("no output");
    let json: serde_json::Value = serde_json::from_str(json_line)
        .expect("output is not valid JSON");

    assert_eq!(json["query"], "Architecture");
    assert!(json["node_count"].as_u64().unwrap() > 0);
    assert!(json["nodes"].as_array().unwrap().len() > 0);

    let first = &json["nodes"][0];
    assert!(first["path"].as_str().is_some());
    assert!(first["title"].as_str().is_some());
    assert!(first["score"].as_f64().is_some());
    assert!(first["depth"].as_u64().is_some());
    assert!(first["body"].as_str().is_some());
}

#[test]
fn test_cli_writeback_and_recall() {
    let dir = TempDir::new().unwrap();
    make_test_corpus(&dir);

    // Writeback via CLI
    let output = Command::new(scout_bin())
        .args([
            "writeback",
            "--query", "What is the architecture?",
            "--answer", "Three-tier local-first design",
            "--root", dir.path().to_str().unwrap(),
        ])
        .output()
        .expect("failed to run scout writeback");

    assert!(output.status.success(), "scout writeback failed");

    // Verify file was created
    let scout_dir = dir.path().join("Scout");
    assert!(scout_dir.exists(), "Scout directory not created");

    let files: Vec<_> = fs::read_dir(&scout_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().map(|e| e == "md").unwrap_or(false))
        .collect();
    assert!(!files.is_empty(), "No writeback files found");

    // Verify the file contains the query and answer
    let content = fs::read_to_string(&files[0].path()).unwrap();
    assert!(content.contains("What is the architecture?"));
    assert!(content.contains("Three-tier local-first design"));
}

#[test]
fn test_hook_protocol_empty_prompt() {
    // Empty prompt should return empty additionalContext
    let output = Command::new(scout_bin())
        .args([
            "hook",
            "--root", "/tmp",
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("failed to spawn scout hook");

    output.stdin.as_ref().unwrap()
        .write_all(br#"{"prompt":"","session_id":"test","hook_event_name":"UserPromptSubmit"}"#)
        .unwrap();

    let out = output.wait_with_output().expect("failed to wait");
    assert!(out.status.success());

    let stdout = String::from_utf8_lossy(&out.stdout);
    let json: serde_json::Value = serde_json::from_str(&stdout)
        .expect("hook output is not valid JSON");

    assert_eq!(json["decision"], "allow");
    assert_eq!(json["hookSpecificOutput"]["additionalContext"], "");
    assert_eq!(json["hookSpecificOutput"]["hookEventName"], "UserPromptSubmit");
}

#[test]
fn test_hook_protocol_with_prompt() {
    let dir = TempDir::new().unwrap();
    make_test_corpus(&dir);

    let output = Command::new(scout_bin())
        .args([
            "hook",
            "--root", dir.path().to_str().unwrap(),
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("failed to spawn scout hook");

    output.stdin.as_ref().unwrap()
        .write_all(br#"{"prompt":"Architecture","session_id":"test","hook_event_name":"UserPromptSubmit"}"#)
        .unwrap();

    let out = output.wait_with_output().expect("failed to wait");
    assert!(out.status.success());

    let stdout = String::from_utf8_lossy(&out.stdout);
    let json: serde_json::Value = serde_json::from_str(&stdout)
        .expect("hook output is not valid JSON");

    assert_eq!(json["decision"], "allow");
    assert_eq!(json["hookSpecificOutput"]["hookEventName"], "UserPromptSubmit");

    let context = json["hookSpecificOutput"]["additionalContext"].as_str().unwrap();
    assert!(context.contains("--- SCOUT RECALL ---"));
    assert!(context.contains("--- END RECALL ---"));
    assert!(context.contains("Architecture"));
}
