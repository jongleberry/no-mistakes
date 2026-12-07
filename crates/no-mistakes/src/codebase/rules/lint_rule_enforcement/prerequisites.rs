use super::{config, unproven, CheckFactMap, NoMistakesConfig, Options, SourceStore, RULE_ID};
use crate::codebase::rules::path_filter::filter_rule_files;
use crate::codebase::ts_source::relative_slash_path;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::FindingCause;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

pub(in crate::codebase::rules) fn covered_files(
    root: &Path,
    settings: &NoMistakesConfig,
    files: &[PathBuf],
    id: &str,
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
) -> Result<BTreeSet<PathBuf>> {
    let mut covered = BTreeSet::new();
    for app in settings.rule_applications(RULE_ID) {
        let options: Options = app.try_rule_options()?;
        let Some(required) = options
            .required_rules
            .iter()
            .find(|required| config::canonical_rule(required) == id)
        else {
            continue;
        };
        let selected = filter_rule_files(root, settings, app, files)?;
        if selected.is_empty() {
            continue;
        }
        let Ok(config) = config::load(root, &options, sources) else {
            continue;
        };
        covered.extend(selected.into_iter().filter(|path| {
            unproven(
                &config,
                &relative_slash_path(root, path),
                required,
                path,
                facts,
            )
            .is_none()
        }));
    }
    Ok(covered)
}

pub(super) fn causes(
    id: &str,
    path: &Path,
    file: &str,
    dependent: &BTreeMap<PathBuf, BTreeMap<usize, bool>>,
) -> Vec<FindingCause> {
    let Some(lines) = dependent
        .get(path)
        .filter(|_| config::canonical_rule(id) == "no-var")
    else {
        return Vec::new();
    };
    lines
        .iter()
        .filter(|(_, only_var)| **only_var)
        .map(|(&line, _)| FindingCause {
            kind: "lint-prerequisite",
            file: file.into(),
            line: Some(line),
            callee: Some(crate::codebase::rules::vitest_default_excludes::RULE_ID.into()),
            detail: "The Vitest exclude spread is unanalyzable without the no-var prerequisite."
                .into(),
        })
        .collect()
}

pub fn coalesce(findings: &mut Vec<super::RuleFinding>) {
    use crate::codebase::rules::vitest_default_excludes::RULE_ID as VITEST_RULE;
    let mut covered = BTreeMap::<String, BTreeSet<usize>>::new();
    for finding in findings.iter().filter(|finding| finding.rule == RULE_ID) {
        for cause in &finding.causes {
            if let Some(line) = cause.line.filter(|_| {
                cause.kind == "lint-prerequisite" && cause.callee.as_deref() == Some(VITEST_RULE)
            }) {
                covered.entry(cause.file.clone()).or_default().insert(line);
            }
        }
    }
    if !covered.is_empty() {
        findings.retain(|finding| {
            finding.rule != VITEST_RULE
                || finding.target.as_deref() != Some("unanalyzable")
                || !covered
                    .get(&finding.file)
                    .is_some_and(|lines| lines.contains(&finding.line))
        });
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[test]
fn prerequisite_selection_returns_config_errors() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../test-cases/rules/lint-rule-enforcement/fixture",
    );
    let files = [no_mistakes_invocation::RepoPath::resolve_os_path(&root, "src/clean.js")];
    let sources = super::super::source_store_for_files(&files);
    for (file, message) in [
        ("invalid-options.yml", "unknown"),
        ("invalid-selector.yml", "unclosed"),
    ] {
        let source = std::fs::read(no_mistakes_invocation::RepoPath::resolve_os_path(
            &root,
            &format!("configs/validation/{file}"),
        ))
        .unwrap();
        let config = serde_yaml::from_slice(&source).unwrap();
        let error = covered_files(&root, &config, &files, "no-var", None, &sources).unwrap_err();
        assert!(format!("{error:#}").contains(message), "{file}: {error:#}");
    }
}
