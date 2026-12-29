//! Exported components that a custom wrapper returns, such as `withAuth(Card)`.
use super::types::{component_key, Component};
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::ts_resolver::ImportResolution;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::cell::OnceCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

mod index;
mod lookup;
pub(super) use index::WrapperIndex;
use lookup::{unproven, Lookup};

/// The exports of one file that the component facts leave out, by public name. The
/// value names the wrapper when no code shows that it returns a component.
type FileExports = Vec<(String, Option<String>)>;

#[derive(Default)]
pub(super) struct WrappedComponents(FxHashMap<PathBuf, FileExports>);

impl WrappedComponents {
    pub(super) fn find(
        root: &Path,
        project_root: &Path,
        shared: &CheckFactMap,
        resolver: &dyn ImportResolution,
        index: &OnceCell<WrapperIndex>,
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
        let mut lookup = Lookup {
            root,
            shared,
            resolver,
            index: index.get_or_init(|| WrapperIndex::new(root, shared)),
            resolved: FxHashMap::default(),
        };
        let files = exporting().map(|(path, facts, exports)| {
            let file = relative_slash_path(root, path);
            let found = exports.iter().filter_map(|export| {
                let key = component_key(&file, &export.name);
                let result = lookup.resolve_export(
                    key,
                    path,
                    facts,
                    export,
                    &mut FxHashSet::default(),
                    &mut false,
                )?;
                Some((export.name.clone(), result))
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
