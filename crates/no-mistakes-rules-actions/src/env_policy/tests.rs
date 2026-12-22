pub(super) use super::{compile, lines, scan, Options};
pub(super) use serde_yaml::Value;
pub(super) use std::path::{Path, PathBuf};

pub(super) fn rule_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-env-policy")
}

pub(super) fn read_source(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

pub(super) fn config_options(config_path: &Path) -> Options {
    let value: serde_yaml::Value = serde_yaml::from_str(&read_source(config_path)).unwrap();
    let options = value
        .get("rules")
        .and_then(serde_yaml::Value::as_sequence)
        .and_then(|rules| rules.first())
        .and_then(|rule| rule.get("options"))
        .cloned()
        .unwrap_or(serde_yaml::Value::Null);
    serde_yaml::from_value(options).unwrap()
}

pub(super) fn check_files(
    root: &Path,
    config_path: &Path,
    files: &[PathBuf],
) -> Vec<no_mistakes_rule_kernel::finding::RuleFinding> {
    let opts = config_options(config_path);
    let policy = compile(&opts).unwrap();
    let mut findings: Vec<_> = files
        .iter()
        .flat_map(|file| {
            let source = read_source(file);
            let rel = file
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            let value = serde_yaml::from_str(&source).unwrap_or(serde_yaml::Value::Null);
            super::check_parsed(&rel, &source, &value, &policy).0
        })
        .collect();
    findings.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    findings
}

pub(super) fn config(name: &str) -> PathBuf {
    rule_root().join("configs").join(name)
}

pub(super) fn locate(source: &str, path: &[lines::Seg]) -> usize {
    lines::locate(lines::parse(source).as_ref(), path)
}

pub(super) struct MemoryFiles(pub(super) std::collections::BTreeMap<&'static str, &'static str>);

impl super::unused::TrackedFiles for MemoryFiles {
    fn read(&self, path: &str) -> Option<std::sync::Arc<str>> {
        self.0.get(path).map(|source| std::sync::Arc::from(*source))
    }
}

pub(super) fn unused_result(source: &str, files: MemoryFiles) -> (usize, usize, Vec<String>) {
    let opts: Options = serde_yaml::from_str("unused: true").unwrap();
    let policy = compile(&opts).unwrap();
    let value: Value = serde_yaml::from_str(source).unwrap();
    let (findings, undecidable) =
        scan::check_parsed_with_files("w.yml", source, &value, &policy, Some(&files));
    (
        findings.len(),
        undecidable.len(),
        findings
            .iter()
            .chain(undecidable.iter())
            .map(|finding| finding.message.clone())
            .collect(),
    )
}

pub(super) fn workflow(env: &str, script: &str) -> String {
    format!(
        "env:\n  {env}: value\njobs:\n  build:\n    steps:\n      - run: |\n          {script}\n"
    )
}

pub(super) fn empty_files() -> MemoryFiles {
    MemoryFiles(std::collections::BTreeMap::new())
}

/// The name is in the scope's text, but the scan found no reader for it.
pub(super) fn assert_mentioned_only(result: &(usize, usize, Vec<String>)) {
    assert_eq!((result.0, result.1), (0, 1), "{result:?}");
    assert!(result.2[0].contains("no recognized reader"), "{result:?}");
}
