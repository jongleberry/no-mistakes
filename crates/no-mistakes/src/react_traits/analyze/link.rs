//! Turn the imports a component's file writes into the files they name.

use crate::codebase::import_lookup::ImportLookup;
use crate::imports::relative_string;
use crate::react_traits::report::types::{ComponentFacts, ComponentRef};
use std::path::Path;
use std::sync::Arc;

/// `components`, all of `file`, with their `children` and `dependencies`.
pub(crate) fn link_components(
    components: &[ComponentFacts],
    root: &Path,
    file: &Path,
    lookup: &ImportLookup<'_>,
) -> Vec<ComponentFacts> {
    // Every component of a file shares its imports and its unexported ones.
    let dependencies: Vec<String> = components
        .first()
        .map(|component| {
            component
                .import_specifiers
                .iter()
                .filter_map(|specifier| lookup.module(specifier, file))
                .map(|path| relative_string(root, &path))
                .collect()
        })
        .unwrap_or_default();
    let link = |component: &ComponentFacts| {
        let mut linked = component.clone();
        linked.dependencies.extend(dependencies.iter().cloned());
        let rendered = component.rendered.iter().chain(&component.followed);
        linked.children.extend(rendered.filter_map(|child| {
            let file = match &child.specifier {
                Some(specifier) => relative_string(root, &lookup.module(specifier, file)?),
                None => component.file.clone(),
            };
            Some(ComponentRef {
                name: child.name.clone(),
                file,
            })
        }));
        linked
    };
    let locals = Arc::new(
        components
            .first()
            .map(|component| component.locals.iter().map(link).collect())
            .unwrap_or_default(),
    );
    components
        .iter()
        .map(|component| {
            let mut linked = link(component);
            linked.locals = Arc::clone(&locals);
            linked
        })
        .collect()
}
