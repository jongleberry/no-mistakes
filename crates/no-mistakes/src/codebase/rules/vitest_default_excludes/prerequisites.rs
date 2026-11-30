use super::{finding_for, Application, CheckMode};
use crate::codebase::{check_facts::CheckFactMap, ts_source::SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

pub(super) fn prepare(
    root: &Path,
    config: &NoMistakesConfig,
    apps: &[Application<'_>],
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
) -> Result<BTreeSet<PathBuf>> {
    let paths: Vec<_> = apps
        .iter()
        .filter(|app| compatible(&app.path))
        .map(|app| app.path.clone())
        .collect();
    super::super::lint_rule_enforcement::covered_files(
        root, config, &paths, "no-var", facts, sources,
    )
}

pub(in crate::codebase::rules) fn fallback_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts: Option<&CheckFactMap>,
) -> Result<BTreeMap<PathBuf, BTreeMap<usize, bool>>> {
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
        for array in arrays {
            let Some(finding) = finding_for(array, &app, "", imports) else {
                continue;
            };
            if finding.target.as_deref() == Some("unanalyzable") {
                let only_var = only_var_unknown(array, imports);
                paths
                    .entry(app.path.clone())
                    .or_insert_with(BTreeMap::new)
                    .entry(array.line)
                    .and_modify(|previous| *previous &= only_var)
                    .or_insert(only_var);
            }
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
