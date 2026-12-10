use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn manifest_rule_docs(root: &Path) -> BTreeSet<String> {
    let manifest = std::fs::read_to_string(root.join("scripts/skill-references.json"))
        .expect("read scripts/skill-references.json");
    let entries: serde_json::Value =
        serde_json::from_str(&manifest).expect("scripts/skill-references.json must be valid JSON");
    entries
        .as_array()
        .expect("scripts/skill-references.json must be an array")
        .iter()
        .filter_map(|entry| entry.get("doc")?.as_str().map(str::to_owned))
        .collect()
}

pub(crate) fn reference_path(root: &Path, rule_id: &str) -> PathBuf {
    root.join(format!(
        "plugins/no-mistakes/skills/no-mistakes/references/rules/{rule_id}.md"
    ))
}

pub(crate) fn is_split_rule(root: &Path, rule_id: &str) -> bool {
    reference_path(root, rule_id).is_file()
        && !manifest_rule_docs(root).contains(&format!("docs/rules/{rule_id}.md"))
}

pub(crate) fn rule_page_path(root: &Path, rule_id: &str) -> PathBuf {
    if is_split_rule(root, rule_id) {
        reference_path(root, rule_id)
    } else {
        root.join("docs/rules").join(format!("{rule_id}.md"))
    }
}
