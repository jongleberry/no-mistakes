//! Escape handling for non-literal `import()`/`require()` in unselected files
//! and unresolved namespace exports handed on whole.

use super::found::Found;
use super::Link;
use no_mistakes_core::codebase::dependencies::graph::{
    normalized_slash_path, TemplatePrefixTarget,
};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::fx::FxHashSet;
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
                let target = self
                    .graph
                    .and_then(|graph| graph.template_prefix_target(path, prefix));
                match target {
                    Some(TemplatePrefixTarget::External) => {}
                    Some(TemplatePrefixTarget::Prefixes {
                        prefixes,
                        package_dir,
                        fallback_all,
                    }) => {
                        if *fallback_all {
                            self.escape_all_other_modules(path, found, unresolved_names);
                        } else {
                            let mut matched = false;
                            for module_path in self.facts.ts.keys() {
                                if module_path == path {
                                    continue;
                                }
                                let slash = normalized_slash_path(module_path);
                                if prefixes.iter().any(|p| slash.starts_with(p.as_str())) {
                                    self.module(module_path, found, unresolved_names);
                                    matched = true;
                                }
                            }
                            if !matched {
                                if let Some(dir) = package_dir {
                                    for module_path in self.facts.ts.keys() {
                                        if module_path != path && module_path.starts_with(dir) {
                                            self.module(module_path, found, unresolved_names);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Some(TemplatePrefixTarget::Undeclared) | None => {
                        self.escape_undeclared_prefix(root, path, prefix, found, unresolved_names);
                    }
                }
            }
            None => self.escape_all_other_modules(path, found, unresolved_names),
        }
    }

    fn escape_undeclared_prefix(
        &self,
        root: &Path,
        path: &Path,
        prefix: &str,
        found: &mut Found,
        unresolved_names: &mut FxHashSet<String>,
    ) {
        let stripped = prefix
            .trim_start_matches(ALIAS_MARKS)
            .trim_start_matches('/');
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

    fn escape_all_other_modules(
        &self,
        path: &Path,
        found: &mut Found,
        unresolved_names: &mut FxHashSet<String>,
    ) {
        for module_path in self.facts.ts.keys() {
            if module_path != path {
                self.module(module_path, found, unresolved_names);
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
