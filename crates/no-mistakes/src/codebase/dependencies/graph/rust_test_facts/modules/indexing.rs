use super::{Attachment, Module, Modules, ParsedFile};
use crate::codebase::ts_resolver::normalize_path;
use crate::fx::FxHashSet;
use std::path::{Path, PathBuf};

impl<'a> Modules<'a> {
    pub(super) fn register_modules(&mut self, parsed: &[ParsedFile<'a>], plan_mode: bool) {
        let mut visited = FxHashSet::default();
        let entries = parsed.iter().map(|(file, _, _)| file.as_path());
        for file in entries.clone() {
            if self.roots.contains(file) {
                self.register_tree(file, true, plan_mode, &mut visited);
            }
        }
        for file in entries {
            if !visited.contains(&(file, true)) && !visited.contains(&(file, false)) {
                self.register_tree(file, false, plan_mode, &mut visited);
            }
        }
    }

    fn register_tree(
        &mut self,
        file: &'a Path,
        directory_owned: bool,
        plan_mode: bool,
        visited: &mut FxHashSet<(&'a Path, bool)>,
    ) {
        let mut pending = vec![(file, directory_owned)];
        while let Some((file, directory_owned)) = pending.pop() {
            if !visited.insert((file, directory_owned)) {
                continue;
            }
            let Some((owner, source)) = self.inventory.get(file).copied() else {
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
                self.record_child_link(parent, &declaration.name, child, declaration.test_only);
                pending.push((
                    child,
                    self.roots.contains(child) || declaration.path.is_some(),
                ));
            }
            let effective_dir_owned = directory_owned
                || self.roots.contains(file)
                || file.file_name().is_some_and(|name| name == "mod.rs");
            let inc_mod_dir = if effective_dir_owned {
                file.parent().unwrap_or(file).to_path_buf()
            } else {
                file.parent()
                    .unwrap_or(file)
                    .join(file.file_stem().unwrap_or_default())
            };
            for inc in &source.includes {
                let base = if inc.manifest_relative {
                    owner
                } else {
                    file.parent().unwrap_or(file)
                };
                let Some(child) = self
                    .files
                    .get(&normalize_path(&base.join(&inc.path)))
                    .map(PathBuf::as_path)
                else {
                    self.unresolved_includes
                        .insert(file.to_path_buf(), inc.line);
                    continue;
                };
                let parent = Module {
                    file,
                    inline: inc.scope.clone(),
                };
                self.include_links.push((parent.clone(), child));
                if !plan_mode {
                    continue;
                }
                self.parents
                    .entry(child.to_path_buf())
                    .or_default()
                    .push(Attachment {
                        module: parent.clone(),
                        test_only: false,
                        include_only: true,
                    });
                self.includes_by_module
                    .entry(parent)
                    .or_default()
                    .push(child);
                self.includes_by_file
                    .entry(file)
                    .or_default()
                    .push((inc.scope.clone(), child));
                pending.push((child, child.parent() == Some(inc_mod_dir.as_path())));
            }
        }
    }

    fn record_child_link(
        &mut self,
        parent: Module<'a>,
        name: &'a str,
        child: &'a Path,
        test_only: bool,
    ) {
        let nested = self.children.entry(parent.clone()).or_default();
        nested
            .entry(name)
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
                test_only,
                include_only: false,
            });
    }
}

pub(in super::super) fn declared_file<'a>(
    file: &Path,
    declaration: &super::super::syntax::Module,
    files: &'a crate::fx::PathSet,
    directory_owned: bool,
) -> Option<&'a Path> {
    let parent = file.parent()?;
    let base = if directory_owned
        || declaration.source_relative
        || file.file_name().is_some_and(|name| name == "mod.rs")
    {
        parent.to_path_buf()
    } else {
        parent.join(file.file_stem()?)
    };
    let base = base.join(&declaration.directory);
    if let Some(path) = &declaration.path {
        let directory = if declaration.scope.is_empty() {
            parent
        } else {
            &base
        };
        return files
            .get(&normalize_path(&directory.join(path)))
            .map(std::path::PathBuf::as_path);
    }
    let stem = normalize_path(&base.join(&declaration.name));
    match (
        files.get(&stem.with_extension("rs")),
        files.get(&stem.join("mod.rs")),
    ) {
        (Some(file), None) | (None, Some(file)) => Some(file.as_path()),
        _ => None,
    }
}
