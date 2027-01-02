//! Lazy per-invocation ambient `declare module` lookup for `resolve-check`.
//!
//! Files are walked and read through the shared `SourceAccess` only when an
//! installed-package subpath check is about to report an import `unresolved`.
use crate::codebase::queries::shared::rel_str;
use crate::codebase::ts_resolver::{normalize_path, TsConfigDeclarationScope};
use crate::codebase::ts_source::SourceAccess;
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use crate::fx::FxHashSet;
use dashmap::DashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

#[path = "ambient_load.rs"]
mod load;
#[path = "ambient_packages.rs"]
mod packages;
#[path = "ambient_refs.rs"]
mod refs;
use load::load_ambient_scope;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in super::super) struct AmbientWarning {
    pub(in super::super) file: PathBuf,
    pub(in super::super) message: String,
}

pub(in super::super) enum AmbientCheck {
    Declared,
    Incomplete(Vec<AmbientWarning>),
    NotDeclared,
}

struct SolutionRef {
    path: PathBuf,
    scope: Option<TsConfigDeclarationScope>,
}

struct AmbientScope {
    exact: FxHashSet<String>,
    patterns: Vec<(String, String)>,
    warnings: Vec<AmbientWarning>,
    solution_refs: Vec<SolutionRef>,
}

impl AmbientScope {
    fn matches(&self, specifier: &str) -> bool {
        self.exact.contains(specifier)
            || self.patterns.iter().any(|(prefix, suffix)| {
                specifier.len() >= prefix.len() + suffix.len()
                    && specifier.starts_with(prefix.as_str())
                    && specifier.ends_with(suffix.as_str())
            })
    }
}

#[derive(Default)]
pub(in super::super) struct AmbientModulesCache {
    scopes: DashMap<PathBuf, Arc<OnceLock<AmbientScope>>>,
    file_cache: load::AmbientFileCache,
}

impl AmbientModulesCache {
    pub(super) fn check(
        &self,
        specifier: &str,
        importer_file: &Path,
        root: &Path,
        tsconfig_path: Option<&Path>,
        sources: &dyn SourceAccess,
        workspace: &IndexedWorkspaceMap,
    ) -> AmbientCheck {
        let Some(tsconfig_path) = tsconfig_path else {
            return AmbientCheck::NotDeclared;
        };
        let mut visited = FxHashSet::default();
        self.check_recursive(
            specifier,
            importer_file,
            root,
            tsconfig_path,
            sources,
            workspace,
            &mut visited,
        )
    }

    #[expect(clippy::too_many_arguments, reason = "recursive lookup inputs")]
    fn check_recursive(
        &self,
        specifier: &str,
        importer_file: &Path,
        root: &Path,
        tsconfig_path: &Path,
        sources: &dyn SourceAccess,
        workspace: &IndexedWorkspaceMap,
        visited: &mut FxHashSet<PathBuf>,
    ) -> AmbientCheck {
        let key = normalize_path(tsconfig_path);
        if !visited.insert(key.clone()) {
            return AmbientCheck::NotDeclared;
        }
        let slot = self.scope_for(root, &key, sources, workspace);
        let scope = slot.get().expect("scope_for initializes OnceLock");
        if !scope.solution_refs.is_empty() {
            let mut warnings = scope.warnings.clone();
            let matching = scope.solution_refs.iter().filter(|entry| {
                entry
                    .scope
                    .as_ref()
                    .is_some_and(|s| s.owns_importer(importer_file))
            });
            for entry in matching {
                match self.check_recursive(
                    specifier,
                    importer_file,
                    root,
                    &entry.path,
                    sources,
                    workspace,
                    visited,
                ) {
                    AmbientCheck::Declared => return AmbientCheck::Declared,
                    AmbientCheck::Incomplete(extra) => warnings.extend(extra),
                    AmbientCheck::NotDeclared => {}
                }
            }
            return if warnings.is_empty() {
                AmbientCheck::NotDeclared
            } else {
                AmbientCheck::Incomplete(warnings)
            };
        }
        if scope.matches(specifier) {
            AmbientCheck::Declared
        } else if !scope.warnings.is_empty() {
            AmbientCheck::Incomplete(scope.warnings.clone())
        } else {
            AmbientCheck::NotDeclared
        }
    }

    fn scope_for(
        &self,
        root: &Path,
        tsconfig_path: &Path,
        sources: &dyn SourceAccess,
        workspace: &IndexedWorkspaceMap,
    ) -> Arc<OnceLock<AmbientScope>> {
        let slot = Arc::clone(
            self.scopes
                .entry(tsconfig_path.to_path_buf())
                .or_insert_with(|| Arc::new(OnceLock::new()))
                .value(),
        );
        let _ = slot.get_or_init(|| {
            load_ambient_scope(root, tsconfig_path, sources, workspace, &self.file_cache)
        });
        slot
    }
}

pub(super) fn to_report_warnings(
    warnings: Vec<AmbientWarning>,
    root: &Path,
) -> Vec<super::super::ResolveCheckWarning> {
    warnings
        .into_iter()
        .map(|warning| super::super::ResolveCheckWarning {
            kind: "ambient-declaration-incomplete",
            file: rel_str(&warning.file, root),
            message: warning.message,
        })
        .collect()
}

fn make_warning(root: &Path, file: &Path, reason: &str) -> AmbientWarning {
    let file = normalize_path(file);
    let rel = rel_str(&file, root);
    AmbientWarning {
        file,
        message: format!("{rel}: {reason}; ambient module declarations may be incomplete"),
    }
}

fn push_walk_warning(
    warnings: &mut Vec<AmbientWarning>,
    root: &Path,
    dir: &Path,
    err: ignore::Error,
) {
    if err.io_error().map(std::io::Error::kind) != Some(std::io::ErrorKind::NotFound) {
        warnings.push(make_warning(root, dir, &format!("cannot walk {err}")));
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "ambient_tests.rs"]
mod ambient_tests;
