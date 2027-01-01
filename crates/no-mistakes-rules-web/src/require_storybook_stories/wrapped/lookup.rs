//! Resolves wrapped exports and imported component arguments across modules.
use super::super::coverage::resolve_component_key;
use super::super::types::Component;
use super::super::RULE_ID;
use super::index::WrapperIndex;
use no_mistakes_core::codebase::check_facts::{CheckFactMap, CheckFileFacts};
use no_mistakes_core::codebase::storybook::{ArgumentCall, Shape, WrappedExport};
use no_mistakes_core::codebase::ts_resolver::{normalize_path, ImportResolution};
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::HashSet;
use std::path::Path;

pub(super) struct Lookup<'a> {
    pub(super) root: &'a Path,
    pub(super) shared: &'a CheckFactMap,
    pub(super) resolver: &'a dyn ImportResolution,
    pub(super) index: &'a WrapperIndex,
    pub(super) resolved: FxHashMap<String, Option<Option<String>>>,
}

impl Lookup<'_> {
    pub(super) fn resolve_export(
        &mut self,
        key: String,
        path: &Path,
        facts: &CheckFileFacts,
        export: &WrappedExport,
        visiting: &mut FxHashSet<String>,
        hit_cycle: &mut bool,
    ) -> Option<Option<String>> {
        if let Some(cached) = self.resolved.get(&key) {
            return cached.clone();
        }
        if !visiting.insert(key.clone()) {
            *hit_cycle = true;
            return None;
        }
        let mut nested_cycle = false;
        let result = self.wrapper(path, facts, export, visiting, &mut nested_cycle);
        visiting.remove(&key);
        *hit_cycle |= nested_cycle;
        if result.is_some() || !nested_cycle {
            self.resolved.insert(key, result.clone());
        }
        result
    }

    /// `None` when the export is no component, or nothing suggests that it is.
    fn wrapper(
        &mut self,
        path: &Path,
        facts: &CheckFileFacts,
        export: &WrappedExport,
        visiting: &mut FxHashSet<String>,
        hit_cycle: &mut bool,
    ) -> Option<Option<String>> {
        if export.component {
            return Some(None);
        }
        let shape = export
            .undeclared
            .as_deref()
            .and_then(|name| self.imported(path, facts, name, &self.index.function_keys))
            .and_then(|key| self.index.functions.get(&key));
        match shape {
            Some(Shape::Component(calls)) if *calls == export.calls => return Some(None),
            Some(_) => return None,
            None => {}
        }
        let component = export.component_argument
            || export
                .undeclared_arguments
                .iter()
                .any(|name| self.is_imported_component(path, facts, name, visiting, hit_cycle))
            || export.argument_calls.iter().any(|call| {
                self.argument_call_is_component(path, facts, call, visiting, hit_cycle)
            });
        component.then(|| Some(export.wrapper.clone()))
    }

    fn argument_call_is_component(
        &mut self,
        path: &Path,
        facts: &CheckFileFacts,
        call: &ArgumentCall,
        visiting: &mut FxHashSet<String>,
        hit_cycle: &mut bool,
    ) -> bool {
        let shape = call
            .undeclared
            .as_deref()
            .and_then(|name| self.imported(path, facts, name, &self.index.function_keys))
            .and_then(|key| self.index.functions.get(&key));
        match shape {
            Some(Shape::Component(calls)) if *calls == call.calls => return true,
            Some(_) => return false,
            None => {}
        }
        call.component_argument
            || call
                .undeclared_arguments
                .iter()
                .any(|name| self.is_imported_component(path, facts, name, visiting, hit_cycle))
            || call.nested_calls.iter().any(|nested| {
                self.argument_call_is_component(path, facts, nested, visiting, hit_cycle)
            })
    }

    fn is_imported_component(
        &mut self,
        path: &Path,
        facts: &CheckFileFacts,
        written: &str,
        visiting: &mut FxHashSet<String>,
        hit_cycle: &mut bool,
    ) -> bool {
        let Some(key) = self.imported(path, facts, written, &self.index.component_or_wrapped_keys)
        else {
            return false;
        };
        self.index.components.contains(&key)
            || self
                .index
                .wrapped_target(&key, self.shared)
                .and_then(|(target_path, target_facts, target_export)| {
                    self.resolve_export(
                        key,
                        target_path,
                        target_facts,
                        target_export,
                        visiting,
                        hit_cycle,
                    )
                })
                .is_some()
    }

    /// `written` is an imported name, or a member of an imported namespace.
    fn imported(
        &self,
        path: &Path,
        facts: &CheckFileFacts,
        written: &str,
        keys: &FxHashSet<String>,
    ) -> Option<String> {
        let (local, member) = match written.split_once('.') {
            Some((local, member)) => (local, Some(member)),
            None => (written, None),
        };
        let imports = &facts.symbols.as_ref()?.imports;
        let import = imports.iter().find(|import| {
            import.local == local
                && !import.is_type_only
                && (import.imported == "*") == member.is_some()
        })?;
        let target = normalize_path(&self.resolver.resolve(&import.source, path)?);
        resolve_component_key(
            self.root,
            self.shared,
            &target,
            member.unwrap_or(&import.imported),
            keys,
            self.resolver,
            (&mut HashSet::new(), None),
        )
    }
}

pub(super) fn unproven(component: Component, wrapper: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        rule: RULE_ID.to_string(),
        file: component.repo_file,
        line: component.line,
        message: format!(
            "Cannot tell whether `{name}` needs a Storybook story, because the code that was read does not show whether `{wrapper}` returns a component, and no reachable story imports `{name}`. Add a story that imports it, use a wrapper in this repository that returns a function or class component, or list `{key}` in `allowComponents` with a reason.",
            name = component.export_name,
            key = component.key,
        ),
        import: None,
        target: Some("unanalyzable".to_string()),
        uncovered_lines: Vec::new(),
    }
}

#[cfg(test)]
mod tests;
