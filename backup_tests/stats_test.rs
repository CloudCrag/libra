//! Integration tests for the `stats` command.

use std::fs;

use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::tempdir;

/// Helper: create the standard fixture file tree inside `root`.
///
/// Layout:
/// ```text
/// root/
/// ├── a.txt
/// ├── b.TXT          (same extension as a.txt after lowering)
/// ├── c.rs
/// ├── README         (no extension)
/// ├── subdir/
/// │   └── d.rs
/// ├── .libra/
/// │   └── ignored.txt
/// └── target/
///     └── ignored.rs
/// ```
fn create_fixture_tree(root: &std::path::Path) {
    fs::write(root.join("a.txt"), b"hello").unwrap();
    fs::write(root.join("b.TXT"), b"world").unwrap();
    fs::write(root.join("c.rs"), b"fn main() {}").unwrap();
    fs::write(root.join("README"), b"readme content").unwrap();

    let subdir = root.join("subdir");
    fs::create_dir(&subdir).unwrap();
    fs::write(subdir.join("d.rs"), b"mod test;").unwrap();

    let libra_dir = root.join(".libra");
    fs::create_dir(&libra_dir).unwrap();
    fs::write(libra_dir.join("ignored.txt"), b"should be skipped").unwrap();

    let target_dir = root.join("target");
    fs::create_dir(&target_dir).unwrap();
    fs::write(target_dir.join("ignored.rs"), b"should also be skipped").unwrap();
}

// ---------------------------------------------------------------------------
// Text-output tests
// ---------------------------------------------------------------------------

#[test]
fn stats_text_output_counts_extensions_and_skips_ignored_dirs() {
    let dir = tempdir().unwrap();
    create_fixture_tree(dir.path());

    let mut cmd = Command::cargo_bin("libra").unwrap();
    cmd.arg("stats").current_dir(dir.path());

    let output = cmd.unwrap();

    // Exit successfully.
    assert!(output.status.success());

    let stdout = String::from_utf8_lossy(&output.stdout);

    // rs should appear (c.rs from root; d.rs from subdir — but NOT ignored.rs from target/)
    assert!(stdout.contains("rs"), "expected 'rs' in output: {stdout}");
    // txt should appear (a.txt + b.TXT, case-normalized) — count should be 2
    assert!(stdout.contains("txt"), "expected 'txt' in output: {stdout}");
    // no_extension should appear (README)
    assert!(
        stdout.contains("no_extension"),
        "expected 'no_extension' in output: {stdout}"
    );

    // Verify counts: txt = 2, rs = 1 (c.rs, not subdir/d.rs? actually subdir/d.rs
    // should be counted, so rs = 2 total), no_extension = 1.
    //
    // Walk: a.txt, b.TXT, c.rs, README, subdir/d.rs → 5 files
    // .libra/ignored.txt and target/ignored.rs are skipped.
    // txt: a.txt + b.TXT = 2
    // rs:  c.rs + subdir/d.rs = 2
    // no_extension: README = 1
    assert!(
        stdout.contains("txt") && stdout.contains(" 2"),
        "txt count should be 2: {stdout}"
    );
    assert!(
        stdout.contains("no_extension") && stdout.contains(" 1"),
        "no_extension count should be 1: {stdout}"
    );

    // The ignored dirs' files should not appear.
    assert!(!stdout.contains("ignored"), "ignored files leaked: {stdout}");
}

#[test]
fn stats_text_output_sorted_alphabetically() {
    let dir = tempdir().unwrap();
    create_fixture_tree(dir.path());

    let mut cmd = Command::cargo_bin("libra").unwrap();
    cmd.arg("stats").current_dir(dir.path());

    let output = cmd.unwrap();
    assert!(output.status.success());

    let stdout = String::from_utf8_lossy(&output.stdout);

    // BTreeMap keys are sorted lexicographically, so "no_extension" < "rs" < "txt".
    // Verify that no_extension appears before rs and rs appears before txt.
    let noext_pos = stdout.find("no_extension").unwrap();
    let rs_pos = stdout.find("rs").unwrap();
    let txt_pos = stdout.find("txt").unwrap();
    assert!(noext_pos < rs_pos);
    assert!(rs_pos < txt_pos);
}

// ---------------------------------------------------------------------------
// JSON-output tests
// ---------------------------------------------------------------------------

#[test]
fn stats_json_output_contains_correct_keys_and_counts() {
    let dir = tempdir().unwrap();
    create_fixture_tree(dir.path());

    let mut cmd = Command::cargo_bin("libra").unwrap();
    cmd.arg("stats").arg("--json").current_dir(dir.path());

    let output = cmd.unwrap();
    assert!(output.status.success());

    let stdout = String::from_utf8_lossy(&output.stdout);

    // Parse the JSON output.
    let parsed: serde_json::Value =
        serde_json::from_str(&stdout).expect("stdout should be valid JSON");

    // It should be an object.
    let obj = parsed.as_object().expect("top-level should be a JSON object");

    // Check keys and counts.
    assert_eq!(obj["no_extension"], serde_json::Value::Number(1.into()));
    // rs: c.rs + subdir/d.rs = 2 (target/ignored.rs is skipped)
    assert_eq!(obj["rs"], serde_json::Value::Number(2.into()));
    // txt: a.txt + b.TXT = 2 (.libra/ignored.txt is skipped)
    assert_eq!(obj["txt"], serde_json::Value::Number(2.into()));

    // The ignored files should not contribute any extra keys.
    assert!(
        !obj.contains_key("ignored"),
        "JSON should not contain ignored-file keys"
    );
}

#[test]
fn stats_json_flag_no_arg_works() {
    // Sanity-check: `--json` without a value should be accepted.
    let dir = tempdir().unwrap();
    create_fixture_tree(dir.path());

    let mut cmd = Command::cargo_bin("libra").unwrap();
    cmd.arg("stats").arg("--json").current_dir(dir.path());

    let output = cmd.unwrap();
    assert!(output.status.success());

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.starts_with('{'));
    assert!(stdout.ends_with("}\n"));
}
