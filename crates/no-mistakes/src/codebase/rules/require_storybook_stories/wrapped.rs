//! Exported components that a custom wrapper returns, such as `withAuth(Card)`.
use super::coverage::{all_react_component_keys, resolve_component_key};
use super::types::{component_key, Component};
use super::RULE_ID;
use crate::codebase::check_facts::{CheckFactMap, CheckFileFacts};
use crate::codebase::storybook::{Shape, WrappedExport};
use crate::codebase::ts_resolver::{normalize_path, ImportResolution};
use crate::codebase::ts_source::relative_slash_path;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// The exports of one file that the component facts leave out, by public name. The
/// value names the wrapper when no code shows that it returns a component.
type FileExports = Vec<(String, Option<String>)>;

#[derive(Default)]
pub(super) struct WrappedComponents(HashMap<PathBuf, FileExports>);

impl WrappedComponents {
    pub(super) fn find(
        root: &Path,
        project_root: &Path,
        shared: &CheckFactMap,
        resolver: &dyn ImportResolution,
    ) -> Self {
        let exporting = || {
            shared.ts.iter().filter_map(|(path, facts)| {
                let exports = &facts.storybook.as_ref()?.wrappers.exports;
                (!exports.is_empty() && path.starts_with(project_root))
                    .then_some((path, facts, exports))
            })
        };
        if exporting().next().is_none() {
            return Self::default();
        }
        // Wrappers are often in a shared package, outside the project.
        let functions = function_shapes(root, shared);
        let lookup = Lookup {
            root,
            shared,
            resolver,
            function_keys: functions.keys().cloned().collect(),
            functions,
            components: all_react_component_keys(root, shared),
        };
        let files = exporting().map(|(path, facts, exports)| {
            let found = exports.iter().filter_map(|export| {
                Some((export.name.clone(), lookup.wrapper(path, facts, export)?))
            });
            (path.clone(), found.collect())
        });
        Self(files.collect())
    }

    pub(super) fn in_file(&self, path: &Path) -> &[(String, Option<String>)] {
        self.0.get(path).map_or(&[], Vec::as_slice)
    }

    /// `keys` with the keys of the wrapped components of the project.
    pub(super) fn with_declared(
        &self,
        mut keys: HashSet<String>,
        project_root: &Path,
    ) -> HashSet<String> {
        for (path, exports) in &self.0 {
            let file = relative_slash_path(project_root, path);
            keys.extend(exports.iter().map(|(name, _)| component_key(&file, name)));
        }
        keys
    }

    /// Adds the finding for a component without a story.
    pub(super) fn report(
        &self,
        component: Component,
        missing: &mut Vec<RuleFinding>,
        unanalyzable: &mut Vec<RuleFinding>,
    ) {
        let wrapper = self
            .in_file(&component.file)
            .iter()
            .find(|(name, _)| *name == component.export_name)
            .and_then(|(_, wrapper)| wrapper.as_deref());
        match wrapper {
            Some(wrapper) => unanalyzable.push(unproven(component, wrapper)),
            None => missing.push(super::effort::missing(component)),
        }
    }
}

struct Lookup<'a> {
    root: &'a Path,
    shared: &'a CheckFactMap,
    resolver: &'a dyn ImportResolution,
    functions: HashMap<String, Shape>,
    function_keys: HashSet<String>,
    components: HashSet<String>,
}

impl Lookup<'_> {
    /// `None` when the export is no component, or nothing suggests that it is.
    fn wrapper(
        &self,
        path: &Path,
        facts: &CheckFileFacts,
        export: &WrappedExport,
    ) -> Option<Option<String>> {
        if export.component {
            return Some(None);
        }
        let shape = export
            .undeclared
            .as_deref()
            .and_then(|name| self.imported(path, facts, name, &self.function_keys))
            .and_then(|key| self.functions.get(&key));
        match shape {
            Some(Shape::Component(calls)) if *calls == export.calls => return Some(None),
            Some(_) => return None,
            None => {}
        }
        let component = export.component_argument
            || export
                .undeclared_arguments
                .iter()
                .any(|name| self.imported(path, facts, name, &self.components).is_some());
        component.then(|| Some(export.wrapper.clone()))
    }

    fn imported(
        &self,
        path: &Path,
        facts: &CheckFileFacts,
        local: &str,
        keys: &HashSet<String>,
    ) -> Option<String> {
        let imports = &facts.symbols.as_ref()?.imports;
        let import = imports
            .iter()
            .find(|import| import.local == local && !import.is_type_only)?;
        let target = normalize_path(&self.resolver.resolve(&import.source, path)?);
        resolve_component_key(
            self.root,
            self.shared,
            &target,
            &import.imported,
            keys,
            self.resolver,
            (&mut HashSet::new(), None),
        )
    }
}

fn function_shapes(root: &Path, shared: &CheckFactMap) -> HashMap<String, Shape> {
    let mut shapes = HashMap::new();
    for (path, facts) in &shared.ts {
        let Some(storybook) = &facts.storybook else {
            continue;
        };
        let file = relative_slash_path(root, path);
        for (name, shape) in &storybook.wrappers.functions {
            shapes.insert(component_key(&file, name), *shape);
        }
    }
    shapes
}

fn unproven(component: Component, wrapper: &str) -> RuleFinding {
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
