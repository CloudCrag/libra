//! Stats command — recursively collects file extension statistics from the
//! current working directory.
//!
//! This is a read-only, repository-agnostic command that walks the file tree
//! (skipping `.libra/` and `target/`) and produces an extension frequency
//! report. Two output formats are supported:
//!
//! - **Text** (default): left-aligned extension names and right-aligned
//!   counts in a simple aligned table written directly to stdout.
//! - **JSON** (`--json`): a `serde_json` pretty-printed object mapping each
//!   lowercased extension (or `"no_extension"`) to its count.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Context;
use clap::Args;
use walkdir::WalkDir;

/// Command-line arguments for the `stats` subcommand.
#[derive(Args, Debug)]
pub struct StatsArgs {
    /// Emit the result as a JSON object instead of a human-readable table.
    #[arg(long)]
    pub json: bool,
}

/// Synchronous entry point dispatched from `cli.rs`.
///
/// Does not require a repository — it operates purely on the filesystem.
pub fn run(args: StatsArgs) -> anyhow::Result<()> {
    let current_dir =
        std::env::current_dir().context("failed to determine current working directory")?;
    let stats = collect_stats(&current_dir)?;

    if args.json {
        let json = serde_json::to_string_pretty(&stats)
            .context("failed to serialize stats to JSON")?;
        println!("{json}");
    } else {
        print_table(&stats);
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

/// Recursively walk `root` and count files by their lowercased extension.
///
/// Directories named `.libra` or `target` are entirely skipped (the walk
/// does not descend into them). Files without an extension are grouped
/// under the key `"no_extension"`.
fn collect_stats(root: &Path) -> anyhow::Result<BTreeMap<String, usize>> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();

    for entry in WalkDir::new(root)
        .into_iter()
        .filter_entry(|e| !is_ignored_dir(e))
    {
        let entry = entry.context("failed to read directory entry")?;

        // Only count regular files — skip directories, symlinks, etc.
        if !entry.file_type().is_file() {
            continue;
        }

        let key = entry
            .path()
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| ext.to_lowercase())
            .unwrap_or_else(|| "no_extension".to_string());

        *counts.entry(key).or_insert(0) += 1;
    }

    Ok(counts)
}

/// Returns `true` when the entry is a directory whose name should cause the
/// entire subtree to be skipped.
fn is_ignored_dir(entry: &walkdir::DirEntry) -> bool {
    if !entry.file_type().is_dir() {
        return false;
    }
    entry.file_name().to_str().is_some_and(|name| name == ".libra" || name == "target")
}

/// Print a simple aligned table: extension names left-aligned, counts
/// right-aligned.
fn print_table(counts: &BTreeMap<String, usize>) {
    if counts.is_empty() {
        return;
    }

    let ext_width = counts.keys().map(|k| k.len()).max().unwrap_or(0);
    let count_width = counts
        .values()
        .map(|v| v.to_string().len())
        .max()
        .unwrap_or(1);

    for (ext, count) in counts {
        println!("{ext:<ext_width$}  {count:>count_width$}");
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn test_collect_stats() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a.txt"), "hello").unwrap();
        fs::write(dir.path().join("b.TXT"), "world").unwrap();
        fs::write(dir.path().join("readme"), "").unwrap();
        fs::create_dir(dir.path().join(".libra")).unwrap();
        fs::write(dir.path().join(".libra/ignored.txt"), "x").unwrap();

        let stats = collect_stats(dir.path()).unwrap();
        assert_eq!(stats.get("txt"), Some(&2));
        assert_eq!(stats.get("no_extension"), Some(&1));
        assert!(!stats.contains_key(".libra")); // 目录被跳过
    }

    #[test]
    fn test_json_flag() {
        let args = StatsArgs { json: true };
        assert!(args.json);
        let args = StatsArgs { json: false };
        assert!(!args.json);
    }
}