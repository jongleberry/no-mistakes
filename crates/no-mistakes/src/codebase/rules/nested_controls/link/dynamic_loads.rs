//! Escape handling for non-literal `import()`/`require()` in unselected files
//! and unresolved namespace exports handed on whole.

use super::escaped::Found;
use super::Link;
use crate::codebase::ts_source::relative_slash_path;
use crate::codebase::workspace_resolution::WorkspaceLoadKind;
use crate::fx::FxHashSet;
use std::path::Path;

/// Characters that only mark an alias, as in `@components`, `~ui` or `#lib`.
const ALIAS_MARKS: &[char] = &['@', '~', '#', '$', '^'];

impl Link<'_> {
    /// Escape exports matching `unresolved_names`, including namespace exports.
    pub(super) fn escape_unresolved_names(
        &self,
        found: &mut Found,
        unresolved_names: &mut FxHashSet<String>,
    ) {
        if unresolved_names.is_empty() {
            return;
        }
        let names: Vec<String> = unresolved_names.iter().cloned().collect();
        for module_path in self.facts.ts.keys() {
            let Some(facts) = self.file(module_path) else {
                continue;
            };
            for name in &names {
                if !facts.exports.contains_key(name) {
                    continue;
                }
                found.add(self.export(module_path, name, &mut FxHashSet::default()));
                if let Some(ns) = self.namespace(module_path, name, &mut FxHashSet::default()) {
                    self.module(&ns, found, unresolved_names);
                }
            }
        }
    }

    /// Escape modules that a non-literal `import()` or `require()` in an unselected file can reach.
    pub(super) fn collect_dynamic_load_escape(
        &self,
        root: &Path,
        path: &Path,
        prefix: Option<&str>,
        found: &mut Found,
        unresolved_names: &mut FxHashSet<String>,
    ) {
        match prefix {
            Some(prefix) if prefix.starts_with("./") || prefix.starts_with("../") => {
                let target = normalize_prefix(root, path, prefix);
                for module_path in self.facts.ts.keys() {
                    if module_path != path
                        && relative_slash_path(root, module_path).starts_with(&target)
                    {
                        self.module(module_path, found, unresolved_names);
                    }
                }
            }
            Some(prefix) => {
                let undeclared = self.workspace.as_deref().is_some_and(|workspace| {
                    workspace.specifier_is_undeclared(prefix, path, WorkspaceLoadKind::Import)
                });
                if !undeclared {
                    return;
                }
                let stripped = prefix.trim_start_matches(ALIAS_MARKS).trim_start_matches('/');
                let needle = format!("/{stripped}");
                for module_path in self.facts.ts.keys() {
                    if module_path == path {
                        continue;
                    }
                    let rel = relative_slash_path(root, module_path);
                    if stripped.is_empty() || rel.starts_with(stripped) || rel.contains(&needle) {
                        self.module(module_path, found, unresolved_names);
                    }
                }
            }
            None => {
                for module_path in self.facts.ts.keys() {
                    if module_path != path {
                        self.module(module_path, found, unresolved_names);
                    }
                }
            }
        }
    }
}

fn normalize_prefix(root: &Path, from: &Path, prefix: &str) -> String {
    let rel_from = relative_slash_path(root, from);
    let mut parts: Vec<&str> = match rel_from.rsplit_once('/') {
        Some((dir, _)) => dir.split('/').filter(|part| !part.is_empty()).collect(),
        None => Vec::new(),
    };
    for segment in prefix.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    let mut joined = parts.join("/");
    if prefix.ends_with('/') && !joined.is_empty() {
        joined.push('/');
    }
    joined
}
