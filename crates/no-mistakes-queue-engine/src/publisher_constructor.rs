//! Follow a local value export to the package constructor, never by spelling alone.
use super::{Import, Project};
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::path::Path;

impl<R: ImportResolverFacade> Project<'_, R> {
    pub(super) fn constructor(&self, path: &Path, import: &Import, class: &str) -> Option<bool> {
        let mut current = path.to_owned();
        let (mut source, mut name) = import.clone();
        let mut seen = std::collections::HashSet::new();
        while seen.insert((current.clone(), source.clone(), name.clone())) {
            if source == "glide-mq" {
                return Some(name == class);
            }
            let Some(target) = self.target(&current, &source) else {
                return (!source.starts_with('.')
                    && !self.resolver.matches_paths_alias(&source, &current))
                .then_some(false);
            };
            current = target;
            let file = self.files.get(&current)?;
            if let Some(next) = file.export_from.get(&name) {
                (source, name) = next.clone();
                continue;
            }
            let local = file
                .reexports
                .iter()
                .find(|(export, _)| export == &name)
                .map(|(_, local)| local.as_str())
                .or_else(|| {
                    (name == "default")
                        .then_some(file.default_export_alias.as_deref())
                        .flatten()
                });
            if let Some((src, imported)) =
                local.and_then(|local| crate::export_origin::imported_binding(file, local))
            {
                source = src.to_owned();
                name = imported.to_owned();
                continue;
            }
            if file.exported_values.contains(&name) {
                return Some(false);
            }
            if let [star] = file.star_exports.as_slice() {
                source = star.clone();
                continue;
            }
            return None;
        }
        None
    }
}
