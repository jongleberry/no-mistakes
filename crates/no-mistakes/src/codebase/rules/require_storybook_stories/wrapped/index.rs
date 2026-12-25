//! The exports of the repository that a wrapped component can refer to.
use super::super::coverage::all_react_component_keys;
use super::super::types::component_key;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::storybook::Shape;
use crate::codebase::ts_source::relative_slash_path;
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// What the whole repository exports: wrappers are often in a shared package,
/// outside the project. Every rule application of a run borrows the same one.
pub(in super::super) struct WrapperIndex {
    pub(super) functions: HashMap<String, Shape>,
    pub(super) function_keys: HashSet<String>,
    pub(super) components: HashSet<String>,
}

impl WrapperIndex {
    pub(super) fn new(root: &Path, shared: &CheckFactMap) -> Self {
        if let Some(observer) = crate::diagnostics::current() {
            observer.increment("storybook.wrapper_index.builds", 1);
        }
        let functions = function_shapes(root, shared);
        Self {
            function_keys: functions.keys().cloned().collect(),
            functions,
            components: all_react_component_keys(root, shared),
        }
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
