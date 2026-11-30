use super::{finding_for, Application, CheckMode};
use crate::codebase::{check_facts::CheckFactMap, ts_source::SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

pub(super) fn prepare(
    root: &Path,
    config: &NoMistakesConfig,
    apps: &[Application<'_>],
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
    coalesce_lint_findings: bool,
) -> Result<BTreeMap<PathBuf, bool>> {
    let paths: Vec<_> = apps
        .iter()
        .filter(|app| compatible(&app.path))
        .map(|app| app.path.clone())
        .collect();
    let mut statuses = super::super::lint_rule_enforcement::prerequisite_status(
        root, config, &paths, "no-var", facts, sources,
    )?;
    statuses.retain(|_, proven| *proven || coalesce_lint_findings);
    Ok(statuses)
}

pub(in crate::codebase::rules) fn fallback_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts: Option<&CheckFactMap>,
) -> Result<BTreeMap<PathBuf, usize>> {
    let Some(facts) = facts else {
        return Ok(BTreeMap::new());
    };
    let root = crate::codebase::ts_resolver::normalize_path(root);
    let mut paths = BTreeMap::new();
    for app in super::applications(&root, config, files)?
        .into_iter()
        .filter(|app| compatible(&app.path))
    {
        let Some(fact) = facts.ts.get(&app.path) else {
            continue;
        };
        let arrays = match app.mode {
            CheckMode::DefaultExport => &fact.vitest_default_excludes.default_export,
            CheckMode::TestLiterals => &fact.vitest_default_excludes.test_literals,
        };
        let imports = facts.vitest_exclude_imports.get(&app.path);
        if let Some(line) = arrays
            .iter()
            .filter(|array| {
                only_var_unknown(array, imports) && finding_for(array, &app, "", imports).is_some()
            })
            .map(|array| array.line)
            .min()
        {
            paths
                .entry(app.path)
                .and_modify(|earliest: &mut usize| *earliest = (*earliest).min(line))
                .or_insert(line);
        }
    }
    Ok(paths)
}

fn compatible(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext == "js" || ext == "mjs" || ext == "cjs")
}

pub(super) fn only_var_unknown(
    array: &super::ExcludeArray,
    imports: Option<&super::FxHashMap<super::SpreadImport, super::FxHashSet<String>>>,
) -> bool {
    array.var_spread
        && !array.unknown
        && array
            .imports
            .iter()
            .all(|import| imports.is_some_and(|imports| imports.contains_key(import)))
}
