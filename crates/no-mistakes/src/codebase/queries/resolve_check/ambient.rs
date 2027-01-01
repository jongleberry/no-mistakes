//! Lazy per-invocation ambient `declare module` lookup for `resolve-check`.
//!
//! Files are walked and read through the shared `SourceAccess` only when an
//! installed-package subpath check is about to report an import `unresolved`.
use crate::codebase::ts_resolver::{
    load_tsconfig_declaration_scope, normalize_path, TsConfigDeclarationScope,
};
use crate::codebase::ts_source::SourceAccess;
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use crate::fx::FxHashSet;
use dashmap::DashMap;
use ignore::WalkBuilder;
use oxc_ast::ast::{Declaration, Program, Statement, TSModuleReference};
use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;

enum AmbientScope {
    Incomplete,
    Loaded {
        exact: FxHashSet<String>,
        patterns: Vec<(String, String)>,
    },
}

impl AmbientScope {
    fn matches(&self, specifier: &str) -> bool {
        match self {
            Self::Incomplete => true,
            Self::Loaded { exact, patterns } => {
                exact.contains(specifier)
                    || patterns.iter().any(|(prefix, suffix)| {
                        specifier.len() >= prefix.len() + suffix.len()
                            && specifier.starts_with(prefix.as_str())
                            && specifier.ends_with(suffix.as_str())
                    })
            }
        }
    }
}

#[derive(Default)]
pub(in super::super) struct AmbientModulesCache {
    scopes: DashMap<PathBuf, Arc<AmbientScope>>,
}

impl AmbientModulesCache {
    pub(super) fn declares(
        &self,
        specifier: &str,
        root: &Path,
        tsconfig_path: Option<&Path>,
        sources: &dyn SourceAccess,
        workspace: &IndexedWorkspaceMap,
    ) -> bool {
        let Some(tsconfig_path) = tsconfig_path else {
            return false;
        };
        if let Some(existing) = self.scopes.get(tsconfig_path) {
            return existing.matches(specifier);
        }
        let loaded = Arc::new(load_ambient_scope(root, tsconfig_path, sources, workspace));
        let cached = Arc::clone(
            self.scopes
                .entry(tsconfig_path.to_path_buf())
                .or_insert(loaded)
                .value(),
        );
        cached.matches(specifier)
    }
}

fn collect_declaration_files(scope: Arc<TsConfigDeclarationScope>) -> Option<BTreeSet<PathBuf>> {
    let mut candidates: BTreeSet<PathBuf> = scope.explicit_files().iter().cloned().collect();
    for walk_root in scope.walk_roots() {
        match std::fs::symlink_metadata(walk_root) {
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(_) => return None,
            Ok(_) => {}
        }
        let filter_scope = Arc::clone(&scope);
        let walker = WalkBuilder::new(walk_root)
            .standard_filters(false)
            .filter_entry(move |entry| {
                !entry.file_type().is_some_and(|ft| ft.is_dir())
                    || !filter_scope.skips_dir(entry.path(), entry.depth() == 0)
            })
            .build();
        for entry in walker {
            let entry = entry.ok()?;
            if entry.file_type().is_some_and(|ft| ft.is_file())
                && scope.owns_declaration(entry.path())
            {
                candidates.insert(normalize_path(entry.path()));
            }
        }
    }
    Some(candidates)
}

fn load_ambient_scope(
    root: &Path,
    tsconfig_path: &Path,
    sources: &dyn SourceAccess,
    workspace: &IndexedWorkspaceMap,
) -> AmbientScope {
    let Some(scope) = load_tsconfig_declaration_scope(root, tsconfig_path, sources, workspace)
    else {
        return AmbientScope::Incomplete;
    };
    let Some(candidates) = collect_declaration_files(Arc::new(scope)) else {
        return AmbientScope::Incomplete;
    };
    let mut exact = FxHashSet::default();
    let mut patterns = Vec::new();
    for path in candidates {
        let source = match sources.read_source_path(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(_) => return AmbientScope::Incomplete,
        };
        let Ok(names) = no_mistakes_ts_facts::ast::with_program(&path, &source, |program, _| {
            collect_ambient_names(program)
        }) else {
            return AmbientScope::Incomplete;
        };
        for name in names {
            match name.split_once('*') {
                None => {
                    exact.insert(name);
                }
                Some((prefix, suffix)) if !suffix.contains('*') => {
                    patterns.push((prefix.to_owned(), suffix.to_owned()));
                }
                Some(_) => {}
            }
        }
    }
    AmbientScope::Loaded { exact, patterns }
}

fn collect_ambient_names(program: &Program<'_>) -> Vec<String> {
    let is_module = program.body.iter().any(|statement| match statement {
        Statement::TSImportEqualsDeclaration(import) => matches!(
            &import.module_reference,
            TSModuleReference::ExternalModuleReference(_)
        ),
        other => matches!(
            other,
            Statement::ImportDeclaration(_)
                | Statement::ExportDeclaration(_)
                | Statement::ExportNamedDeclaration(_)
                | Statement::ExportAllDeclaration(_)
                | Statement::ExportFromDeclaration(_)
                | Statement::ExportDefaultDeclaration(_)
                | Statement::TSExportAssignment(_)
        ),
    });
    if is_module {
        return Vec::new();
    }
    program
        .body
        .iter()
        .filter_map(|statement| match statement.as_declaration() {
            Some(Declaration::TSExternalModuleDeclaration(module)) if module.declare => {
                Some(no_mistakes_ts_facts::ast::js_literal(&module.id).into_owned())
            }
            _ => None,
        })
        .collect()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "ambient_tests.rs"]
mod ambient_tests;
