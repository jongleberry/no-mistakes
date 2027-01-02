//! The `analyzeProject()` path: the same report over the request's prepared
//! facts and resolver inputs.

use super::helpers::{self, filter_importers, is_story, is_test, split_target};
use super::link::{Linker, Symbols};
use super::read;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::import_lookup::ImportInputs;
use crate::imports::relative_string;
use crate::react_traits::pipeline::run::discover_react_files_from_visible;
use crate::react_traits::report::types::UsagesReport;
use anyhow::Result;
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Recover declarations when the prepared facts lack the target's export names.
fn recovered_prop_types(
    shared: &crate::codebase::check_facts::CheckFactMap,
    session: &AnalysisSession,
    target: &Path,
) -> Option<Vec<String>> {
    if shared
        .ts
        .get(target)
        .is_some_and(|facts| facts.parse_error.is_none())
    {
        return None;
    }
    session.recovered_prop_types(target, || {
        // A failed read is not lost: without names, the caller reads the exports of
        // the target, and that puts it in `incompleteFiles`.
        // ast-grep-ignore: no-discarded-source-read
        let source = session.read_source(target).ok()?;
        helpers::declared_prop_type_names(target, &source)
    })
}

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
    let reads = read::Reads::default();
    let symbols = |path: &Path| -> Symbols {
        let facts = shared.ts.get(path)?;
        if facts.parse_error.is_none() {
            let Some(usage) = facts
                .react_usages
                .as_ref()
                .filter(|u| !u.forwards.is_empty() || !u.loader_gaps.is_empty())
            else {
                return facts.symbols.clone();
            };
            let symbols = facts.symbols.as_ref()?;
            let read = reads.entry(path.to_path_buf()).or_insert_with(|| {
                let mut symbols = (**symbols).clone();
                symbols.imports.extend_from_slice(&usage.forwards);
                Ok((Arc::new(usage.clone()), Arc::new(symbols), Arc::default()))
            });
            return read::symbols(&read);
        }
        let read = reads
            .entry(path.to_path_buf())
            .or_insert_with(|| read::failed(facts));
        read::symbols(&read)
    };
    // Asking for the symbols of every scanned file puts the unread ones in `reads`.
    files.par_iter().for_each(|file| {
        symbols(file);
    });
    let facts: Vec<_> = files
        .iter()
        .filter_map(|file| Some((file, shared.ts.get(file)?.react_usages.as_ref()?)))
        .collect();
    let linker = Linker {
        lookup: resolution.lookup(),
        symbols: &symbols,
        target: &target_abs,
        symbol: symbol.as_deref(),
        answers: Default::default(),
    };
    let (callsites, importers) = super::report::matches(&root, &facts, &linker);
    let prepared = prepared_target_path(&root, &target_abs);
    let target = if shared.ts.contains_key(&prepared) {
        prepared
    } else {
        helpers::target_file(&candidate, &target_abs)
    };
    // Outside the inventory, obtain both projections from one session read,
    // whether this is the explicit target or a hop through a public barrel.
    let sources = resolution.session.existing_sources_for(&root);
    let details = |path: &Path| {
        if shared.ts.contains_key(path) {
            return symbols(path);
        }
        let read = reads.entry(path.to_owned()).or_insert_with(|| {
            read::read_with_target(path, sources.as_deref(), resolution.session, Some(&root))
        });
        read::symbols(&read)
    };
    let selection = include.prop_types.then(|| {
        if symbol.is_none() {
            details(&target);
        }
        super::selection::resolve(&target, symbol.as_deref(), &linker.lookup, &details)
    });
    let components = selection
        .as_ref()
        .and_then(|selected| {
            if let Some(facts) = shared.ts.get(&selected.file) {
                return Some(Arc::clone(&facts.ts.react_components));
            }
            let read = reads.get(&selected.file)?;
            Some(Arc::clone(&read.as_ref().ok()?.2))
        })
        .unwrap_or_default();
    let prop_types = include.prop_types.then(|| {
        recovered_prop_types(shared, resolution.session, &target).unwrap_or_else(|| {
            let names = reads
                .get(&target)
                .map(|r| read::symbols(&r))
                .unwrap_or_else(|| symbols(&target));
            helpers::prop_type_names_or_unread(names)
        })
    });
    let mut incomplete_files = read::report_gaps(&root, &reads, &linker);
    Ok(UsagesReport {
        target: read::target(
            relative_string(&root, &candidate),
            symbol,
            selection.as_ref(),
            &components,
            &mut incomplete_files,
        ),
        callsites,
        stories: include
            .stories
            .then(|| filter_importers(&importers, is_story)),
        tests: include.tests.then(|| filter_importers(&importers, is_test)),
        prop_types,
        incomplete_files,
    })
}
