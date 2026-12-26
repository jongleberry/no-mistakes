use super::super::syntax::unexpanded::Target;
use super::files::DeclaredFile;
use super::{declared_files, Attachment, Module, Modules, ParsedFile};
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
            let extra = source
                .unexpanded
                .written
                .iter()
                .filter_map(|item| match &item.target {
                    Target::Module(module)
                        if plan_mode && item.within.is_none() && !item.quoted =>
                    {
                        Some((module, true))
                    }
                    _ => None,
                });
            for (declaration, extra_file) in source.modules.iter().map(|m| (m, false)).chain(extra)
            {
                let parent = Module {
                    file,
                    inline: declaration.scope.clone(),
                };
                let files = self.files;
                let children = declared_files(file, declaration, files, directory_owned, plan_mode);
                // A visible default cannot account for an excluded cfg_attr path.
                let expected = 1 + declaration
                    .conditional_paths
                    .iter()
                    .filter(|(_, test)| !test)
                    .count();
                if plan_mode
                    && !declaration.test_only
                    && children.iter().filter(|child| !child.test_only).count() < expected
                {
                    self.unresolved_modules.insert(file.to_path_buf());
                }
                for child in children {
                    if extra_file {
                        self.extra_module_files
                            .entry(file)
                            .or_default()
                            .push(child.file);
                    } else {
                        self.record_child_link(parent.clone(), &declaration.name, &child);
                    }
                    let owns_directory = self.roots.contains(child.file) || child.by_path;
                    pending.push((child.file, owns_directory));
                }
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
                    self.unresolved_includes.insert(file.to_path_buf());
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
                        expr_include: inc.expr_position,
                    });
                self.includes_by_module
                    .entry(parent)
                    .or_default()
                    .push(child);
                self.includes_by_file.entry(file).or_default().push((
                    inc.scope.clone(),
                    child,
                    inc.test_only,
                ));
                pending.push((child, child.parent() == Some(inc_mod_dir.as_path())));
            }
        }
    }

    fn record_child_link(&mut self, parent: Module<'a>, name: &'a str, child: &DeclaredFile<'a>) {
        let nested = self.children.entry(parent.clone()).or_default();
        let files = nested.entry(name).or_default();
        files.add(child.file, child.conditional);
        let test_only = child.test_only;
        let link = (parent.inline.clone(), name, child.file, test_only);
        let links = self.children_by_file.entry(parent.file).or_default();
        if !links.contains(&link) {
            links.push(link);
        }
        self.parents
            .entry(child.file.to_path_buf())
            .or_default()
            .push(Attachment {
                module: parent,
                test_only,
                include_only: false,
                expr_include: false,
            });
    }
}
