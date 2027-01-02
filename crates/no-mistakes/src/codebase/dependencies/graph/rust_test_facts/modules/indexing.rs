use super::files::{DeclaredFile, ModuleFiles};
use super::{Attachment, ChildEntry, Module, Modules, ParsedFile};
use crate::codebase::ts_resolver::normalize_path;
use crate::fx::FxHashSet;
use std::path::{Path, PathBuf};

impl<'a> Modules<'a> {
    pub(super) fn register_modules(
        &mut self,
        parsed: &[ParsedFile<'a>],
        build_files: &crate::fx::PathSet,
        plan_mode: bool,
        links: Option<&super::super::super::LinkedInputs>,
    ) {
        let files = ModuleFiles {
            inventory: self.files,
            links,
        };
        let mut visited = FxHashSet::default();
        let entries = parsed.iter().map(|(file, _, _)| file.as_path());
        for file in entries.clone() {
            if self.roots.contains(file) {
                self.register_tree(file, true, plan_mode, &files, &mut visited);
            }
        }
        for file in entries {
            if (plan_mode && build_files.contains(file))
                || visited.contains(&(file, true))
                || visited.contains(&(file, false))
            {
                continue;
            }
            self.register_tree(file, false, plan_mode, &files, &mut visited);
        }
    }

    fn register_tree(
        &mut self,
        file: &'a Path,
        directory_owned: bool,
        plan_mode: bool,
        files: &ModuleFiles<'a, '_>,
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
                let parent = Module {
                    file,
                    inline: declaration.scope.clone(),
                };
                let declared = files.declared_files(file, declaration, directory_owned, plan_mode);
                let mut pending_aliases = Vec::new();
                for child in &declared {
                    self.record_child_link(parent.clone(), declaration, child);
                    if child.link_alias {
                        pending_aliases.push(child.file);
                    } else {
                        for alias in pending_aliases.drain(..) {
                            let list = self.link_aliases.entry(child.file).or_default();
                            if !list.contains(&alias) {
                                list.push(alias);
                            }
                        }
                        let owns_directory = self.roots.contains(child.file) || child.by_path;
                        pending.push((child.file, owns_directory));
                    }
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
                let children = files.get_all(&normalize_path(&base.join(&inc.path)));
                if children.is_empty() {
                    self.unresolved_includes.insert(file.to_path_buf());
                    continue;
                }
                let parent = Module {
                    file,
                    inline: inc.scope.clone(),
                };
                if let Some((&last, rest)) = children.split_last() {
                    let list = self.link_aliases.entry(last.as_path()).or_default();
                    for alias in rest {
                        let alias = alias.as_path();
                        if !list.contains(&alias) {
                            list.push(alias);
                        }
                    }
                }
                for child in children.into_iter().map(PathBuf::as_path) {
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
                        .entry(parent.clone())
                        .or_default()
                        .push(child);
                    self.includes_by_file.entry(file).or_default().push((
                        inc.scope.clone(),
                        child,
                        inc.test_only,
                        inc.expr_position,
                    ));
                    pending.push((child, child.parent() == Some(inc_mod_dir.as_path())));
                }
            }
        }
    }

    fn record_child_link(
        &mut self,
        parent: Module<'a>,
        declaration: &'a super::super::syntax::Module,
        child: &DeclaredFile<'a>,
    ) {
        let name = declaration.name.as_str();
        let test_only = child.test_only;
        if !child.link_alias {
            let nested = self.children.entry(parent.clone()).or_default();
            let files = nested.entry(name).or_default();
            files.add(child.file, child.conditional);
        }
        let link = (
            parent.inline.clone(),
            name,
            child.file,
            test_only,
            declaration.features.as_slice(),
        );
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

    pub(in super::super) fn link_aliases(&self, file: &Path) -> &[&'a Path] {
        self.link_aliases
            .get(file)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    pub(in super::super) fn child_file_links(&self, file: &Path) -> &[ChildEntry<'a>] {
        self.children_by_file
            .get(file)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
}
