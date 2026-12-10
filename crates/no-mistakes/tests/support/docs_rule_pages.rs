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

fn reference_rule_ids(root: &Path) -> BTreeSet<String> {
    let Ok(entries) =
        std::fs::read_dir(root.join("plugins/no-mistakes/skills/no-mistakes/references/rules"))
    else {
        return BTreeSet::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            entry
                .file_name()
                .to_str()?
                .strip_suffix(".md")
                .map(str::to_owned)
        })
        .collect()
}

pub(crate) struct RulePages {
    root: PathBuf,
    generated_docs: BTreeSet<String>,
    reference_rules: BTreeSet<String>,
}

impl RulePages {
    pub(crate) fn load(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            generated_docs: manifest_rule_docs(root),
            reference_rules: reference_rule_ids(root),
        }
    }

    pub(crate) fn is_split_rule(&self, rule_id: &str) -> bool {
        self.reference_rules.contains(rule_id)
            && !self
                .generated_docs
                .contains(&format!("docs/rules/{rule_id}.md"))
    }

    pub(crate) fn rule_page_path(&self, rule_id: &str) -> PathBuf {
        if self.is_split_rule(rule_id) {
            reference_path(&self.root, rule_id)
        } else {
            self.root.join("docs/rules").join(format!("{rule_id}.md"))
        }
    }
}

pub(crate) fn reference_path(root: &Path, rule_id: &str) -> PathBuf {
    root.join(format!(
        "plugins/no-mistakes/skills/no-mistakes/references/rules/{rule_id}.md"
    ))
}
