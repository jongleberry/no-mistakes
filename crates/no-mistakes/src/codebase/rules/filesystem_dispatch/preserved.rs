use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct PreserveRootOptions {
    roots: Option<Vec<PathBuf>>,
}

pub(super) fn filesystem_rule_target_roots(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    rule_ids: &[&str],
) -> anyhow::Result<Vec<PathBuf>> {
    filesystem_rule_target_roots_with_inferred(root, config, rule_ids, &mut Default::default())
}

pub(super) fn filesystem_rule_target_roots_with_inferred(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    rule_ids: &[&str],
    inferred: &mut crate::codebase::config::InferredRoots,
) -> anyhow::Result<Vec<PathBuf>> {
    let mut roots = Vec::new();
    for rule_id in rule_ids {
        roots.extend(rule_preserved_roots(root, config, rule_id, inferred)?);
    }
    Ok(sort_dedup_roots(roots))
}

pub(super) fn filesystem_rule_preserved_roots(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    rule_id: &str,
) -> anyhow::Result<Vec<PathBuf>> {
    rule_preserved_roots(root, config, rule_id, &mut Default::default())
}

fn rule_preserved_roots(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    rule_id: &str,
    inferred: &mut crate::codebase::config::InferredRoots,
) -> anyhow::Result<Vec<PathBuf>> {
    let mut roots = Vec::new();
    for rule in config.rule_applications(rule_id) {
        // A `tests` selector on its own selects files anywhere in the repository.
        let tests_only = rule_id == super::INTEGRATION_TEST_NO_MOCKS && rule.projects.is_empty();
        if rule_id == super::FORBIDDEN_WORKSPACE_CLOSURE || tests_only {
            roots.push(root.to_path_buf());
        }
        roots.extend(super::super::target_roots_with_inferred(
            root, config, rule, inferred,
        ));
        if !rule_supports_discovery_roots(rule_id) {
            continue;
        }
        let opts: PreserveRootOptions = rule.try_rule_options()?;
        if let Some(option_roots) = opts.roots {
            roots.extend(
                option_roots
                    .into_iter()
                    .map(|path| crate::config::resolve(root, &path)),
            );
        }
    }
    Ok(sort_dedup_roots(roots))
}

fn rule_supports_discovery_roots(rule_id: &str) -> bool {
    matches!(
        rule_id,
        super::AGENTS_MD_MAX_SIZE
            | super::CSHARP_MAX_LINES_PER_FILE
            | super::RUST_MAX_LINES_PER_FILE
            | super::RUST_NO_INLINE_ALLOWS
            | super::RUST_NO_INLINE_TESTS
            | super::SWIFT_MAX_LINES_PER_FILE
    )
}

fn sort_dedup_roots(mut roots: Vec<PathBuf>) -> Vec<PathBuf> {
    roots.sort();
    roots.dedup();
    roots
}
