use std::path::{Path, PathBuf};

pub(crate) struct RulePages {
    root: PathBuf,
}

impl RulePages {
    pub(crate) fn load(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
        }
    }

    pub(crate) fn rule_page_path(&self, rule_id: &str) -> PathBuf {
        reference_path(&self.root, rule_id)
    }
}

pub(crate) fn reference_path(root: &Path, rule_id: &str) -> PathBuf {
    root.join(format!(
        "plugins/no-mistakes/skills/no-mistakes/references/rules/{rule_id}.md"
    ))
}
