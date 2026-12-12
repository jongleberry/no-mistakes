use super::{declared_file, Attachment, Module, Modules, ParsedFile};
use crate::fx::FxHashSet;
use std::path::Path;

impl<'a> Modules<'a> {
    pub(super) fn register_modules(&mut self, parsed: &[ParsedFile<'a>]) {
        let mut visited = FxHashSet::default();
        let entries = parsed.iter().map(|(file, _, _)| file.as_path());
        for file in entries.clone() {
            if self.roots.contains(file) {
                self.register_tree(file, true, &mut visited);
            }
        }
        for file in entries {
            if !visited.contains(&(file, true)) && !visited.contains(&(file, false)) {
                self.register_tree(file, false, &mut visited);
            }
        }
    }

    fn register_tree(
        &mut self,
        file: &'a Path,
        directory_owned: bool,
        visited: &mut FxHashSet<(&'a Path, bool)>,
    ) {
        let mut pending = vec![(file, directory_owned)];
        while let Some((file, directory_owned)) = pending.pop() {
            if !visited.insert((file, directory_owned)) {
                continue;
            }
            let Some((_, source)) = self.inventory.get(file).copied() else {
                continue;
            };
            for declaration in &source.modules {
                let Some(child) = declared_file(file, declaration, self.files, directory_owned)
                else {
                    continue;
                };
                let parent = Module {
                    file,
                    inline: declaration.scope.clone(),
                };
                let nested = self.children.entry(parent.clone()).or_default();
                nested
                    .entry(declaration.name.as_str())
                    .and_modify(|existing| {
                        if *existing != Some(child) {
                            *existing = None;
                        }
                    })
                    .or_insert(Some(child));
                self.parents
                    .entry(child.to_path_buf())
                    .or_default()
                    .push(Attachment {
                        module: parent,
                        test_only: declaration.test_only,
                    });
                pending.push((
                    child,
                    self.roots.contains(child) || declaration.path.is_some(),
                ));
            }
        }
    }
}
