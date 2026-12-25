//! The `analyzeProject()` path: the same report over the request's prepared
//! facts and resolver inputs.

use super::helpers::{self, filter_importers, is_story, is_test, split_target};
use super::link::{Linker, Symbols};
use super::read;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::import_lookup::ImportInputs;
use crate::codebase::ts_source::facts::react_analysis::usages::UsageFileFacts;
use crate::imports::relative_string;
use crate::react_traits::pipeline::run::discover_react_files_from_visible;
use crate::react_traits::report::types::{UsagesReport, UsagesTarget};
use anyhow::Result;
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The prop types of a broken target. The reports of a request share one parse.
#[derive(Clone)]
struct RecoveredPropTypes(Option<Vec<String>>);

/// The prop types of a target that does not parse, read as the separate call reads
/// them. `None` for a target that parses: its export names are known already.
fn recovered_prop_types(
    root: &Path,
    shared: &crate::codebase::check_facts::CheckFactMap,
    session: &AnalysisSession,
    target: &Path,
) -> Option<Vec<String>> {
    let facts = shared.ts.get(target)?;
    facts.parse_error.as_ref()?;
    // The session keeps this read too, so asking first costs no parse.
    read::reread_file(root, target, facts, session).err()?;
    let recovered = session.keep_read(root, target, || {
        // A failed read is not lost: without names, the caller reads the exports of
        // the target, and that puts it in `incompleteFiles`.
        // ast-grep-ignore: no-discarded-source-read
        let source = session.read_source(target).ok();
        RecoveredPropTypes(
            source.and_then(|source| helpers::declared_prop_type_names(target, &source)),
        )
    });
    recovered?.0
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
            return facts.symbols.clone();
        }
        let read = reads
            .entry(path.to_path_buf())
            .or_insert_with(|| read::reread_file(&root, path, facts, resolution.session));
        read::symbols(&read)
    };
    let reread: Vec<(&PathBuf, Arc<UsageFileFacts>)> = files
        .par_iter()
        .filter_map(|file| {
            symbols(file);
            let read = reads.get(file)?;
            Some((file, Arc::clone(&read.as_ref().ok()?.0)))
        })
        .collect();
    let facts: Vec<_> = files
        .iter()
        .filter_map(|file| Some((file, shared.ts.get(file)?.react_usages.as_ref()?)))
        .chain(reread.iter().map(|(file, facts)| (*file, &**facts)))
        .collect();
    let linker = Linker {
        lookup: resolution.lookup(),
        symbols: &symbols,
        target: &target_abs,
        symbol: symbol.as_deref(),
        answers: Default::default(),
    };
    let (callsites, importers) = super::report::matches(&root, &facts, &linker);
    let prop_types = include.prop_types.then(|| {
        let prepared = prepared_target_path(&root, &target_abs);
        let target = if shared.ts.get(&prepared).is_some() {
            prepared
        } else {
            helpers::target_file(&candidate, &target_abs)
        };
        recovered_prop_types(&root, shared, resolution.session, &target)
            .unwrap_or_else(|| helpers::prop_type_names_or_unread(symbols(&target)))
    });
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
        incomplete_files: read::incomplete_files(&root, &reads),
    })
}
