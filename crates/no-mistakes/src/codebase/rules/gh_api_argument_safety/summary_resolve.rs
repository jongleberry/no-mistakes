//! Cross-file wrapper resolution with memoized summaries and cycle detection.

use super::{
    builtin_export, ExportEntry, FileSummary, ForwardProgram, ForwardSpec, LocalExpr,
    ResolvedCallee, WrapperSpec,
};
use crate::codebase::ts_resolver::{
    normalize_path, ImportResolution, ScopedImportResolver, TsConfigCatalog,
    WorkspaceFallbackResolver,
};
use crate::codebase::ts_source::SourceStore;
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

const MAX_RESOLVE_DEPTH: usize = 6;

pub(in super::super) struct WrapperResolver<'a> {
    sources: &'a SourceStore,
    catalog: Option<&'a TsConfigCatalog>,
    visible: crate::fx::PathSet,
    workspace: IndexedWorkspaceMap,
    summaries: HashMap<PathBuf, Option<FileSummary>>,
    resolutions: HashMap<(PathBuf, String), Option<PathBuf>>,
}

impl<'a> WrapperResolver<'a> {
    pub(in super::super) fn new(
        root: &Path,
        sources: &'a SourceStore,
        catalog: Option<&'a TsConfigCatalog>,
        visible_files: &[PathBuf],
    ) -> Self {
        let visible = visible_files.iter().map(|p| normalize_path(p)).collect();
        let workspace =
            crate::codebase::package_analysis::load_indexed_from_source_store(root, sources)
                .unwrap_or_default();
        Self { sources, catalog, visible, workspace, summaries: HashMap::new(), resolutions: HashMap::new() }
    }

    fn resolve_module_file(&mut self, from: &Path, specifier: &str) -> Option<PathBuf> {
        let key = (normalize_path(from), specifier.to_owned());
        if let Some(cached) = self.resolutions.get(&key) {
            return cached.clone();
        }
        let resolved = self.catalog.and_then(|catalog| {
            let scoped = ScopedImportResolver::from_lookup(catalog, &self.visible, None);
            let fallback = WorkspaceFallbackResolver::new(&scoped, &self.workspace, &self.visible);
            fallback.resolve(specifier, &key.0).map(|p| normalize_path(&p))
        });
        self.resolutions.insert(key, resolved.clone());
        resolved
    }

    pub(in super::super) fn summary_for(&mut self, file: &Path) -> Option<&FileSummary> {
        let path = normalize_path(file);
        if !self.summaries.contains_key(&path) {
            let summary = self.sources.read_path(&path).ok().and_then(|src| {
                no_mistakes_ts_facts::ast::with_program(&path, &src, |prog, _| {
                    FileSummary::from_program(prog)
                })
                .ok()
            });
            self.summaries.insert(path.clone(), summary);
        }
        self.summaries.get(&path).and_then(Option::as_ref)
    }

    pub(in super::super) fn resolve_expr(
        &mut self,
        file: &Path,
        expr: &LocalExpr,
        depth: usize,
        seen: &mut BTreeSet<(PathBuf, String)>,
    ) -> Option<ResolvedCallee> {
        if depth > MAX_RESOLVE_DEPTH {
            return None;
        }
        match expr {
            LocalExpr::Ident(name) => self.resolve_local(file, name, depth + 1, seen),
            LocalExpr::Import { source, export } => self.resolve_import(file, source, export, depth + 1, seen),
            LocalExpr::Namespace(source) => builtin_export(source, "default"),
            LocalExpr::Member(obj, member) => self.resolve_member(file, obj, member, depth + 1, seen),
            LocalExpr::PromisifyCall { wrapper, inner } => {
                if self.resolve_expr(file, wrapper, depth + 1, seen) != Some(ResolvedCallee::Promisify) {
                    return None;
                }
                match self.resolve_expr(file, inner, depth + 1, seen)? {
                    ResolvedCallee::Spec(spec) if spec.program_index.is_some() => Some(ResolvedCallee::Spec(spec)),
                    _ => None,
                }
            }
            LocalExpr::Forward(fwd) => self.resolve_forward(file, fwd, depth + 1, seen),
        }
    }

    fn resolve_member(
        &mut self,
        file: &Path,
        obj: &LocalExpr,
        member: &str,
        depth: usize,
        seen: &mut BTreeSet<(PathBuf, String)>,
    ) -> Option<ResolvedCallee> {
        let base = match obj {
            LocalExpr::Namespace(source) => LocalExpr::Namespace(source.clone()),
            LocalExpr::Ident(name) => self.summary_for(file)?.locals.get(name)?.clone(),
            _ => return None,
        };
        match base {
            LocalExpr::Namespace(source) => builtin_export(&source, member).or_else(|| {
                let target = self.resolve_module_file(file, &source)?;
                self.resolve_export(&target, member, depth, seen)
            }),
            LocalExpr::Import { source, export } => {
                self.resolve_import(file, &source, &format!("{export}.{member}"), depth, seen)
            }
            _ => None,
        }
    }

    pub(in super::super) fn resolve_local(
        &mut self,
        file: &Path,
        name: &str,
        depth: usize,
        seen: &mut BTreeSet<(PathBuf, String)>,
    ) -> Option<ResolvedCallee> {
        let key = (normalize_path(file), format!("local:{name}"));
        if !seen.insert(key.clone()) {
            return None;
        }
        let expr = self.summary_for(file)?.locals.get(name).cloned();
        let result = expr.and_then(|e| self.resolve_expr(file, &e, depth, seen));
        seen.remove(&key); result
    }

    fn resolve_import(&mut self, file: &Path, source: &str, export: &str, depth: usize, seen: &mut BTreeSet<(PathBuf, String)>) -> Option<ResolvedCallee> {
        builtin_export(source, export).or_else(|| {
            let target = self.resolve_module_file(file, source)?;
            self.resolve_export(&target, export, depth, seen)
        })
    }

    fn resolve_export(
        &mut self,
        file: &Path,
        export: &str,
        depth: usize,
        seen: &mut BTreeSet<(PathBuf, String)>,
    ) -> Option<ResolvedCallee> {
        if depth > MAX_RESOLVE_DEPTH {
            return None;
        }
        let key = (normalize_path(file), format!("export:{export}"));
        if !seen.insert(key.clone()) {
            return None;
        }
        let (entry, stars) = {
            let summary = self.summary_for(file)?;
            (summary.exports.get(export).cloned(), summary.star_reexports.clone())
        };
        let result = match entry {
            Some(ExportEntry::Local(expr)) => self.resolve_expr(file, &expr, depth + 1, seen),
            Some(ExportEntry::Reexport { source, export }) => self.resolve_import(file, &source, &export, depth + 1, seen),
            None => stars.into_iter().find_map(|source| self.resolve_import(file, &source, export, depth + 1, seen)),
        };
        seen.remove(&key);
        result
    }

    fn resolve_forward(
        &mut self,
        file: &Path,
        fwd: &ForwardSpec,
        depth: usize,
        seen: &mut BTreeSet<(PathBuf, String)>,
    ) -> Option<ResolvedCallee> {
        let ResolvedCallee::Spec(inner) = self.resolve_expr(file, &fwd.callee, depth, seen)? else {
            return None;
        };
        let program_index = match fwd.program_arg {
            ForwardProgram::FixedGh => None,
            ForwardProgram::Param(idx) => {
                inner.program_index?;
                Some(idx)
            }
        };
        Some(ResolvedCallee::Spec(WrapperSpec {
            program_index,
            argv_index: fwd.argv_param_index,
            includes_api: inner.includes_api && !fwd.prepends_api,
        }))
    }
}
