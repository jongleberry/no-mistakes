use anyhow::Result;
use no_mistakes_rule_kernel::paths::normalize_path;
use no_mistakes_rule_kernel::source_access::RuleSources;
use no_mistakes_workflow_topology::ci_workflows::{
    WorkflowDocumentError, WorkflowDocumentErrorKind, WorkflowYamlSource,
};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

#[derive(Default)]
pub(crate) struct FsSources {
    reads: AtomicUsize,
}

impl FsSources {
    pub(crate) fn physical_read_count(&self) -> usize {
        self.reads.load(Ordering::Relaxed)
    }
}

impl RuleSources for FsSources {
    fn read_path(&self, path: &Path) -> Result<Arc<str>, Arc<std::io::Error>> {
        self.reads.fetch_add(1, Ordering::Relaxed);
        std::fs::read_to_string(path)
            .map(Arc::from)
            .map_err(Arc::new)
    }

    fn read_source_path(&self, path: &Path) -> Result<Arc<str>, Arc<std::io::Error>> {
        self.reads.fetch_add(1, Ordering::Relaxed);
        std::fs::read(path)
            .map(|bytes| Arc::from(String::from_utf8_lossy(&bytes).into_owned()))
            .map_err(Arc::new)
    }
}

impl WorkflowYamlSource for FsSources {
    fn parse_workflow_yaml(
        &self,
        path: &Path,
    ) -> Result<Arc<serde_yaml::Value>, WorkflowDocumentError> {
        let source = std::fs::read_to_string(path).map_err(|error| WorkflowDocumentError {
            kind: WorkflowDocumentErrorKind::Read,
            message: error.to_string(),
        })?;
        serde_yaml::from_str(&source)
            .map(Arc::new)
            .map_err(|error| WorkflowDocumentError {
                kind: WorkflowDocumentErrorKind::Parse,
                message: error.to_string(),
            })
    }

    fn read_workflow_source(&self, path: &Path) -> Option<Arc<str>> {
        self.read_path(path).ok()
    }
}

pub(crate) fn test_case_path(rel: &str) -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases")
            .join(rel),
    )
}

pub(crate) fn discover_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect_files(root, &mut files);
    files.sort();
    files
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name == ".git" || name == "node_modules" {
                    continue;
                }
            }
            collect_files(&path, out);
        } else if path.is_file() {
            out.push(path);
        }
    }
}

#[derive(Deserialize)]
struct MinimalConfig {
    #[serde(default)]
    rules: Vec<MinimalRule>,
}

#[derive(Deserialize)]
struct MinimalRule {
    rule: String,
    #[serde(default)]
    options: serde_yaml::Value,
}

pub(crate) fn load_rule_options<T: DeserializeOwned>(
    config_path: &Path,
    rule_id: &str,
) -> Result<T> {
    let text = std::fs::read_to_string(config_path)?;
    let cfg: MinimalConfig = serde_yaml::from_str(&text)?;
    let rule = cfg
        .rules
        .into_iter()
        .find(|entry| entry.rule == rule_id)
        .ok_or_else(|| anyhow::anyhow!("missing rule {rule_id} in {}", config_path.display()))?;
    let value = if rule.options.is_null() {
        serde_yaml::Value::Mapping(Default::default())
    } else {
        rule.options
    };
    Ok(serde_yaml::from_value(value)?)
}

pub(crate) fn materialize_saved_fixture(source: &Path) -> tempfile::TempDir {
    let destination = tempfile::TempDir::new().expect("create fixture destination");
    for entry in ignore::WalkBuilder::new(source)
        .hidden(false)
        .ignore(false)
        .git_ignore(false)
        .git_global(false)
        .git_exclude(false)
        .require_git(false)
        .parents(false)
        .build()
        .map(Result::unwrap)
        .filter(|entry| entry.path() != source)
    {
        let relative = entry.path().strip_prefix(source).unwrap();
        let target = destination.path().join(relative);
        if entry
            .file_type()
            .is_some_and(|file_type| file_type.is_dir())
        {
            std::fs::create_dir_all(&target).unwrap();
        } else {
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            std::fs::copy(entry.path(), &target).unwrap();
        }
    }
    destination
}
