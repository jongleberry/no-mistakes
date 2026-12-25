//! A stale baseline finding must point at the entry to remove.
//!
//! The source line has to name the symbol and the file of the entry. Write each entry of a
//! fixture on one line, or the line of the finding holds only its opening brace.

use serde_json::Value;

/// Counts the removed sites of the whole baseline, and its fix regenerates the file.
const WHOLE_BASELINE_RULE: &str = "postgres-lock-inventory";

pub fn assert_stale_rows(label: &str, outcome: &Value) {
    for list in ["rules", "advisories"] {
        for finding in outcome["report"][list].as_array().into_iter().flatten() {
            if finding["target"] == "stale-baseline" && finding["rule"] != WHOLE_BASELINE_RULE {
                let message = finding["message"].as_str().unwrap_or_default();
                let line = finding["sourceLine"].as_str().unwrap_or_default();
                assert!(
                    names_entry(message, line),
                    "{label}: a stale baseline finding is not on the line of its entry: {finding}"
                );
            }
        }
    }
}

fn names_entry(message: &str, line: &str) -> bool {
    let Some((_, entry)) = message.split_once(" entry for ") else {
        return false;
    };
    let entry = entry.split(": ").next().unwrap_or(entry);
    let quoted = entry.split('`').skip(1).step_by(2).collect::<Vec<_>>();
    if quoted.is_empty() {
        // The Markdown rules name only the file, whose key may be relative to a project.
        return line.contains(entry.rsplit('/').next().unwrap_or(entry));
    }
    quoted.iter().all(|name| line.contains(name))
}
