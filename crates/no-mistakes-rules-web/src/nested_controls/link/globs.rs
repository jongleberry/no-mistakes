//! Escapes produced by `import.meta.glob` calls and unreadable globs.

use super::found::{EscapeCause, Found};
use super::unresolved::Resolve;
use super::Link;
use no_mistakes_core::codebase::dependencies::extract::ComputedGlob;
use no_mistakes_core::codebase::dependencies::graph::glob_may_match_code;
use no_mistakes_core::codebase::queries::glob_may_load;
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_core::fx::FxHashSet;
use std::path::Path;

impl Link<'_> {
    pub(super) fn collect_glob_target_escapes(
        &self,
        path: &Path,
        found: &mut Found,
        unresolved_names: &mut FxHashSet<String>,
    ) {
        let Some(graph) = self.graph else {
            return;
        };
        for glob_target in graph.glob_targets(path) {
            if glob_target.asset_query {
                continue;
            }
            match glob_target.import_name.as_deref() {
                None => self.module(&glob_target.target, found, unresolved_names),
                Some(name) => {
                    self.escape_module_export(&glob_target.target, name, found, unresolved_names);
                }
            }
        }
    }

    pub(super) fn escape_module_export(
        &self,
        file: &Path,
        name: &str,
        found: &mut Found,
        unresolved_names: &mut FxHashSet<String>,
    ) {
        let resolved = self.export(file, name, &mut FxHashSet::default());
        if resolved.is_some() {
            found.add(resolved);
        } else if let Some(unresolved) =
            self.barrel_unresolved(file, name, &mut FxHashSet::default())
        {
            unresolved_names.insert(unresolved);
        } else if let Some((decl_file, specifier)) =
            self.unresolved_namespace(file, name, &mut FxHashSet::default())
        {
            self.escape_unresolved_specifier(&decl_file, &specifier, found, unresolved_names);
        }
        if let Some(module) = self.namespace(file, name, &mut FxHashSet::default()) {
            self.module(&module, found, unresolved_names);
        }
    }

    /// Code-matching unreadable or unresolved `import.meta.glob` calls in `path`.
    pub(in super::super) fn unread_globs(
        &self,
        path: &Path,
        ts: &TsFileFacts,
    ) -> Vec<ComputedGlob> {
        let graph_unresolved = self
            .graph
            .map(|graph| graph.unresolved_globs(path))
            .unwrap_or_default();
        let mut globs: Vec<ComputedGlob> = ts
            .namespaces
            .computed_globs
            .iter()
            .filter(|glob| !glob.asset_query && glob_may_match_code(glob))
            .chain(graph_unresolved.iter())
            .cloned()
            .collect();
        globs.sort_by_key(|glob| glob.line);
        globs
    }

    pub(super) fn collect_unread_glob_escape(
        &self,
        path: &Path,
        glob: &ComputedGlob,
        found: &mut Found,
        unresolved_names: &mut FxHashSet<String>,
    ) {
        for module_path in self.facts.ts.keys() {
            if module_path == path || !glob_may_load(path, glob, module_path) {
                continue;
            }
            match glob.import_name.as_deref() {
                None => self.module(module_path, found, unresolved_names),
                Some(name) => {
                    self.escape_module_export(module_path, name, found, unresolved_names);
                }
            }
        }
    }

    pub(super) fn escape_module_stars(
        &self,
        file: &Path,
        stars: &[String],
        found: &mut Found,
        unresolved_names: &mut FxHashSet<String>,
    ) {
        for specifier in stars {
            match self.resolve_status(file, specifier) {
                Resolve::File(module) => self.module(&module, found, unresolved_names),
                Resolve::Unresolved => {
                    self.escape_unresolved_specifier(file, specifier, found, unresolved_names);
                }
                Resolve::External => {}
            }
        }
    }

    pub(super) fn collect_unselected_load_escapes(
        &self,
        root: &Path,
        mut loads: Vec<UnselectedLoad>,
        found: &mut Found,
    ) {
        loads.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
        for load in loads {
            let mut load_unresolved = FxHashSet::default();
            let cause = load.cause();
            found.set_cause(cause);
            match load.kind {
                UnselectedLoadKind::Dynamic(prefix) => {
                    self.collect_dynamic_load_escape(
                        root,
                        &load.path,
                        prefix.as_deref(),
                        found,
                        &mut load_unresolved,
                    );
                }
                UnselectedLoadKind::Glob(glob) => {
                    self.collect_unread_glob_escape(&load.path, &glob, found, &mut load_unresolved);
                }
            }
            self.escape_unresolved_names(found, &mut load_unresolved);
        }
    }
}

pub(super) struct UnselectedLoad {
    pub(super) file: String,
    pub(super) line: usize,
    pub(super) path: std::path::PathBuf,
    pub(super) kind: UnselectedLoadKind,
}

pub(super) enum UnselectedLoadKind {
    Dynamic(Option<String>),
    Glob(ComputedGlob),
}

impl UnselectedLoad {
    fn sort_key(&self) -> (&str, usize, u8) {
        let tag = match self.kind {
            UnselectedLoadKind::Dynamic(_) => 0,
            UnselectedLoadKind::Glob(_) => 1,
        };
        (self.file.as_str(), self.line, tag)
    }

    fn cause(&self) -> EscapeCause {
        match &self.kind {
            UnselectedLoadKind::Dynamic(prefix) => EscapeCause::DynamicLoad {
                file: self.file.clone(),
                line: self.line,
                has_prefix: prefix.is_some(),
            },
            UnselectedLoadKind::Glob(_) => EscapeCause::UnreadGlob {
                file: self.file.clone(),
                line: self.line,
            },
        }
    }
}
