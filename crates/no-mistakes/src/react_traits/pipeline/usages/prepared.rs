//! The `analyzeProject()` path: the same report over the request's prepared
//! facts and resolver inputs.

use super::helpers::{self, filter_importers, is_story, is_test, same_path, split_target};
use super::link::{Linker, Symbols};
use crate::codebase::import_lookup::ImportInputs;
use crate::imports::relative_string;
use crate::react_traits::pipeline::run::discover_react_files_from_visible;
use crate::react_traits::report::types::{UsagesReport, UsagesTarget};
use anyhow::Result;
use std::path::{Path, PathBuf};

fn prepared_target_path(root: &Path, target_abs: &Path) -> PathBuf {
    let path = root
        .canonicalize()
        .ok()
        .and_then(|canonical_root| {
            target_abs
                .strip_prefix(&canonical_root)
                .ok()
                .and_then(|relative| {
                    no_mistakes_invocation::RepoPath::from_relative_os_path(relative).ok()
                })
                .map(|repo_path| repo_path.to_os_path(root))
        })
        .unwrap_or_else(|| target_abs.to_path_buf());
    crate::codebase::ts_resolver::normalize_path(&path)
}

pub fn run_usages_with_loaded_config_and_facts(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    target: &str,
    scan_targets: &[String],
    include: &super::UsagesInclude,
    shared: &crate::codebase::check_facts::CheckFactMap,
    resolution: &ImportInputs<'_>,
) -> Result<UsagesReport> {
    let root = crate::codebase::ts_source::normalize_discovery_path(root);
    let file_config = crate::react_traits::pipeline::check::file_config_from_loaded(config);
    let (path_part, symbol) = split_target(target);
    let candidate = crate::react_traits::pipeline::resolve_existing_target(&root, path_part)?;
    let target_abs = candidate.canonicalize()?;
    let files =
        discover_react_files_from_visible(&root, &file_config, scan_targets, shared.files())?;
    let symbols = |path: &Path| -> Symbols {
        let Some(facts) = shared.ts.get(path) else {
            return Ok(None);
        };
        match &facts.parse_error {
            Some(error) => Err(format!("failed to parse {}: {error}", path.display())),
            None => Ok(facts.symbols.clone()),
        }
    };
    let mut facts = Vec::new();
    for file in &files {
        // A scanned file that failed could render the target.
        symbols(file).map_err(anyhow::Error::msg)?;
        if let Some(found) = shared.ts.get(file).and_then(|f| f.react_usages.as_ref()) {
            facts.push((file, found));
        }
    }
    let linker = Linker {
        lookup: resolution.lookup(),
        symbols: &symbols,
        target: &target_abs,
        symbol: symbol.as_deref(),
        answers: Default::default(),
    };
    let (callsites, importers) = super::report::matches(&root, &facts, &linker)?;
    let prop_types = include.prop_types.then(|| {
        let mut path = prepared_target_path(&root, &target_abs);
        if shared.ts.get(&path).is_none() {
            let normalized_candidate = crate::codebase::ts_resolver::normalize_path(&candidate);
            if same_path(&normalized_candidate, &target_abs) {
                path = normalized_candidate;
            }
        }
        let facts = shared.ts.get(&path).map(|facts| &**facts);
        helpers::prop_type_names_from_facts(&path, facts, resolution.session)
    });
    let (prop_types, prop_types_error) = helpers::prop_type_fields(prop_types);
    Ok(UsagesReport {
        target: UsagesTarget {
            file: relative_string(&root, &candidate),
            symbol,
        },
        callsites,
        stories: include
            .stories
            .then(|| filter_importers(&importers, is_story)),
        tests: include.tests.then(|| filter_importers(&importers, is_test)),
        prop_types,
        prop_types_error,
    })
}
