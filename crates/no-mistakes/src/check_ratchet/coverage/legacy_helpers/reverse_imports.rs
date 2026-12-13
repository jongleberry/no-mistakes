use super::super::{is_indexable, SqlScopes};
use crate::codebase::{
    analysis_session::AnalysisSession,
    ts_resolver::{normalize_path, ScopedImportResolver, TsConfigCatalog},
    ts_source::{
        facts::{collect_file_facts_from_program, TsFactContext, TsFactPlan},
        relative_slash_path, SourceStore,
    },
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

pub(super) struct ReverseImports {
    importers: BTreeMap<PathBuf, BTreeSet<PathBuf>>,
    opaque_files: BTreeSet<PathBuf>,
}

pub(super) fn build(
    scopes: &SqlScopes,
    visible_paths: &crate::fx::PathSet,
    sources: &SourceStore,
    tsconfig_catalog: Option<&TsConfigCatalog>,
    session: &AnalysisSession,
) -> ReverseImports {
    let workspace = session.workspace(&scopes.root);
    let fallback;
    let catalog = match tsconfig_catalog {
        Some(catalog) => catalog,
        None => {
            fallback = TsConfigCatalog::from_visible_and_sources_with_workspace(
                &scopes.root,
                std::slice::from_ref(&scopes.root),
                sources.inventory().paths().as_ref(),
                sources,
                &workspace,
            );
            &fallback
        }
    };
    let resolver = ScopedImportResolver::new_in_session(catalog, visible_paths, session);
    let mut importers: BTreeMap<PathBuf, BTreeSet<PathBuf>> = BTreeMap::new();
    let mut opaque_files = BTreeSet::new();
    let mut indexable: Vec<&PathBuf> = visible_paths.iter().filter(|p| is_indexable(p)).collect();
    indexable.sort();
    for file in indexable {
        let parsed = sources.read_path(file).ok().and_then(|source| {
            session
                .with_recovered_program(file, &source, |program, text, parse_error| {
                    let facts = collect_file_facts_from_program(
                        file,
                        TsFactPlan::imports(),
                        &TsFactContext::default(),
                        text,
                        program,
                        None,
                        None,
                    );
                    (parse_error.is_some(), facts.imports)
                })
                .ok()
        });
        let Some((has_error, imports)) = parsed else {
            opaque_files.insert(file.clone());
            continue;
        };
        if has_error || imports.iter().any(|import| import.computed) {
            opaque_files.insert(file.clone());
        }
        for import in imports.into_iter().filter(|import| !import.computed) {
            let target = resolver
                .resolve(&import.specifier, file)
                .or_else(|| {
                    workspace.resolve_specifier_from_file_visible(
                        &import.specifier,
                        file,
                        visible_paths,
                    )
                })
                .map(|path| normalize_path(&path));
            if let Some(target) = target {
                importers.entry(target).or_default().insert(file.clone());
            }
        }
    }
    ReverseImports {
        importers,
        opaque_files,
    }
}

impl ReverseImports {
    pub(super) fn has_uncovered_opaque(&self, scopes: &SqlScopes, rule: &str) -> bool {
        self.opaque_files.iter().any(|file| {
            let rel = relative_slash_path(&scopes.root, file);
            !scopes.embedded_covers(Some(rule), file, &rel)
        })
    }

    pub(super) fn has_uncovered_importer(
        &self,
        scopes: &SqlScopes,
        rule: &str,
        helper: &Path,
    ) -> bool {
        let mut visited = BTreeSet::from([helper.to_path_buf()]);
        let mut queue = VecDeque::from([helper.to_path_buf()]);
        while let Some(target) = queue.pop_front() {
            let Some(incoming) = self.importers.get(&target) else {
                continue;
            };
            for importer in incoming {
                if !visited.insert(importer.clone()) {
                    continue;
                }
                let rel = relative_slash_path(&scopes.root, importer);
                if !scopes.embedded_covers(Some(rule), importer, &rel) {
                    return true;
                }
                queue.push_back(importer.clone());
            }
        }
        false
    }
}
