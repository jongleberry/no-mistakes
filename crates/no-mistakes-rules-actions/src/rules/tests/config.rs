// no-mistakes-disable-file test-correspondence: shared test harness for rules:: unit tests

use no_mistakes_rule_kernel::config::analysis_policy::{Effort, Unanalyzable};
use no_mistakes_rule_kernel::config::rules::RuleDef;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct TestProject {
    pub(crate) root: Option<String>,
    pub(crate) include: Vec<String>,
    pub(crate) exclude: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct TestFilesystem {
    pub(crate) skip_directories: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct TestConfig {
    pub(crate) unanalyzable: Option<Unanalyzable>,
    pub(crate) effort: Option<Effort>,
    pub(crate) filesystem: TestFilesystem,
    pub(crate) projects: BTreeMap<String, TestProject>,
    pub(crate) rules: Vec<RuleDef>,
}

pub(crate) fn rule_fixture_root(rule: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules")
        .join(rule)
        .join("fixture")
}

pub(crate) fn discover_yaml_and_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if path.file_name().and_then(|n| n.to_str()) != Some("node_modules") {
                    stack.push(path);
                }
            } else {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}
