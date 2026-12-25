//! The exports of the repository that a wrapped component can refer to.
use super::super::coverage::all_react_component_keys;
use super::super::types::component_key;
use crate::codebase::check_facts::{CheckFactMap, CheckFileFacts};
use crate::codebase::storybook::{Shape, WrappedExport};
use crate::codebase::ts_source::relative_slash_path;
use crate::fx::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};

/// What the whole repository exports: wrappers are often in a shared package,
/// outside the project. Every rule application of a run borrows the same one.
pub(in super::super) struct WrapperIndex {
    pub(super) functions: FxHashMap<String, Shape>,
    pub(super) function_keys: FxHashSet<String>,
    pub(super) components: FxHashSet<String>,
    pub(super) wrapped: FxHashMap<String, (PathBuf, usize)>,
    pub(super) component_or_wrapped_keys: FxHashSet<String>,
}

impl WrapperIndex {
    pub(super) fn new(root: &Path, shared: &CheckFactMap) -> Self {
        if let Some(observer) = crate::diagnostics::current() {
            observer.increment("storybook.wrapper_index.builds", 1);
        }
        let functions = function_shapes(root, shared);
        let mut components: FxHashSet<String> = all_react_component_keys(root, shared)
            .into_iter()
            .collect();
        for (key, shape) in &functions {
            if *shape == Shape::Component(0) {
                components.insert(key.clone());
            }
        }
        let wrapped = wrapped_exports(root, shared);
        let component_or_wrapped_keys = components
            .iter()
            .chain(wrapped.keys())
            .cloned()
            .collect();
        Self {
            function_keys: functions.keys().cloned().collect(),
            functions,
            components,
            wrapped,
            component_or_wrapped_keys,
        }
    }

    pub(super) fn wrapped_target<'a>(
        &'a self,
        key: &str,
        shared: &'a CheckFactMap,
    ) -> Option<(&'a Path, &'a CheckFileFacts, &'a WrappedExport)> {
        let (path, idx) = self.wrapped.get(key)?;
        let facts = shared.ts.get(path)?;
        let export = facts.storybook.as_ref()?.wrappers.exports.get(*idx)?;
        Some((path.as_path(), facts, export))
    }
}

fn function_shapes(root: &Path, shared: &CheckFactMap) -> FxHashMap<String, Shape> {
    let mut shapes = FxHashMap::default();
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

fn wrapped_exports(root: &Path, shared: &CheckFactMap) -> FxHashMap<String, (PathBuf, usize)> {
    let mut wrapped = FxHashMap::default();
    for (path, facts) in &shared.ts {
        let Some(storybook) = &facts.storybook else {
            continue;
        };
        let file = relative_slash_path(root, path);
        for (index, export) in storybook.wrappers.exports.iter().enumerate() {
            if !export.component {
                wrapped.insert(component_key(&file, &export.name), (path.clone(), index));
            }
        }
    }
    wrapped
}
