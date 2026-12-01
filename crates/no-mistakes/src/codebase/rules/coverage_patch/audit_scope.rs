use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::schema::RuleDef;
use no_mistakes_rules_quality::coverage_patch::{CoveragePatchRuleOptions, RULE_ID};
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Directive audit scope for one `coverage-patch` application: only files the
/// diff against `options.base` changed. An unreadable base or invalid options
/// keep the full scope; the rule itself reports those errors.
pub(crate) fn narrow_to_changed(
    sources: &SourceStore,
    root: &Path,
    rule: &RuleDef,
    files: Vec<PathBuf>,
) -> Vec<PathBuf> {
    let Some(base) = rule
        .strict_rule_options::<CoveragePatchRuleOptions>()
        .and_then(CoveragePatchRuleOptions::validate)
        .ok()
        .map(|options| options.base)
    else {
        return files;
    };
    let Ok(changed) =
        super::super::changed_lines::changed_lines_shared(sources, root, &base, &files, RULE_ID)
    else {
        return files;
    };
    let changed: BTreeSet<_> = changed.into_keys().collect();
    files
        .into_par_iter()
        .filter(|path| changed.contains(&relative_slash_path(root, path)))
        .collect()
}
