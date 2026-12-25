//! Facts for files that `skipDirectories` hides but a checked file re-exports
//! from. They are read to find where a definition comes from, and are never
//! checked themselves.

use super::forms::with_forwarded_imports;
use super::origin::resolve_export_source;
use super::types::export_source_load_kind;
use super::SourceFile;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{CheckFactMap, CheckFactPlan, CheckFileFacts};
use crate::codebase::ts_resolver::{normalize_path, ScopedImportResolver, TsConfigCatalog};
use crate::codebase::ts_source::{
    relative_slash_path, FrozenPathRemapper, SourceStore, TS_JS_EXTENSIONS,
};
use crate::codebase::ts_symbols::ExportKind;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) type Origins = Option<Arc<OriginOnlyFacts>>;

#[derive(Default)]
pub(crate) struct OriginOnlyFacts {
    /// Every visible file, so that re-exports resolve as without a skip entry.
    pub(crate) inventory: Vec<PathBuf>,
    /// The hidden files that a re-export reaches. `None` means that the request
    /// had already collected the facts.
    pub(crate) files: BTreeMap<PathBuf, Option<Arc<CheckFileFacts>>>,
}

/// The facts of `path` that hold its symbols, from the checked files or from the
/// origin-only files.
pub(super) fn facts_for<'a>(shared: &'a CheckFactMap, path: &Path) -> Option<&'a CheckFileFacts> {
    let checked = shared.ts.get(path).map(Arc::as_ref);
    checked
        .filter(|facts| facts.symbols.is_some())
        .or_else(|| {
            let origins = shared.unique_export_origins.as_ref()?;
            origins.files.get(path)?.as_deref()
        })
        .or(checked)
}

/// Follows the re-exports of the collected files into hidden files, and reads
/// those, and only those, once.
#[doc(hidden)]
pub fn collect_origin_only_facts(
    session: &AnalysisSession,
    root: &Path,
    inventory: &[PathBuf],
    catalog: &TsConfigCatalog,
    sources: &SourceStore,
    shared: &mut CheckFactMap,
) {
    let inventory: Vec<PathBuf> = inventory.iter().map(|path| normalize_path(path)).collect();
    let checked: BTreeSet<PathBuf> = shared.files().iter().map(|p| normalize_path(p)).collect();
    let hidden: BTreeSet<&PathBuf> = inventory
        .iter()
        .filter(|path| !checked.contains(*path) && is_source(path))
        .collect();
    if hidden.is_empty() {
        return;
    }
    let visible = inventory.iter().cloned().collect::<crate::fx::PathSet>();
    let resolver = ScopedImportResolver::new_in_session(catalog, &visible, session);
    let workspace = crate::codebase::package_analysis::load_from_files_with_session(
        root,
        &inventory,
        Some(session),
    )
    .unwrap_or_default();
    let remapper = FrozenPathRemapper::from_paths(inventory.iter().cloned());
    let plan = CheckFactPlan {
        source: true,
        symbols: true,
        member_reads: true,
        ..Default::default()
    };
    let mut origins = BTreeMap::new();
    let mut wave: Vec<PathBuf> = checked.iter().cloned().collect();
    while !wave.is_empty() {
        let mut reached = BTreeSet::new();
        for path in &wave {
            let facts = shared.ts.get(path).map(Arc::as_ref);
            let facts = facts.filter(|facts| facts.symbols.is_some()).or_else(|| {
                let origin: &Option<Arc<CheckFileFacts>> = origins.get(path)?;
                origin.as_deref()
            });
            let Some(symbols) = facts.and_then(|facts| facts.symbols.clone()) else {
                continue;
            };
            for export in &with_forwarded_imports(symbols).exports {
                let ExportKind::ReExport { source, .. } = &export.kind else {
                    continue;
                };
                let load = export_source_load_kind(export);
                let target =
                    resolve_export_source(source, path, &resolver, &workspace, &remapper, load);
                reached.extend(target.filter(|target| hidden.contains(target)));
            }
        }
        reached.retain(|path| !origins.contains_key(path));
        let has_symbols = |path: &PathBuf| {
            let facts = shared.ts.get(path);
            facts.is_some_and(|facts| facts.symbols.is_some())
        };
        let missing: Vec<PathBuf> = reached
            .iter()
            .filter(|path| !has_symbols(path))
            .cloned()
            .collect();
        let collected = crate::codebase::check_facts::collect_fact_map_with_sources(
            session.into(),
            root,
            &missing,
            &plan,
            None,
            sources,
        );
        let mut collected: BTreeMap<_, _> = collected.into_iter().collect();
        for path in &reached {
            let facts = missing
                .contains(path)
                .then(|| Arc::new(collected.remove(path).unwrap_or_default()));
            origins.insert(path.clone(), facts);
        }
        wave = reached.into_iter().collect();
    }
    if !origins.is_empty() {
        shared.unique_export_origins = Some(Arc::new(OriginOnlyFacts {
            inventory,
            files: origins,
        }));
    }
}

/// The origin-only files that can be read, and stand-ins for those that cannot.
/// A stand-in makes every re-export of one name from it the same definition.
pub(super) fn split_origins(root: &Path, shared: &CheckFactMap) -> (Vec<PathBuf>, Vec<SourceFile>) {
    let mut readable = Vec::new();
    let mut unreadable = Vec::new();
    for path in shared
        .unique_export_origins
        .iter()
        .flat_map(|origins| origins.files.keys())
    {
        let usable = facts_for(shared, path).is_some_and(|facts| {
            facts.source.is_some() && facts.symbols.is_some() && facts.parse_error.is_none()
        });
        if usable {
            readable.push(path.clone());
        } else {
            unreadable.push(SourceFile {
                path: path.clone(),
                rel: relative_slash_path(root, path),
                disabled_lines: Default::default(),
                symbols: Arc::default(),
                uncounted: Default::default(),
                disabled: false,
                defer_suppression: false,
                is_nextjs_project: false,
                is_remix_route_module: false,
                unreadable: true,
            });
        }
    }
    (readable, unreadable)
}

fn is_source(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| TS_JS_EXTENSIONS.contains(&ext))
}
