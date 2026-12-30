//! Build scripts are entry points only in their own compilation. A library
//! can mount the same file as a module and resolve its children differently.
use super::{syntax, ModuleFiles, Path, PathBuf, PathSet};
use crate::codebase::lang_frontends::source_text::{read_or_record, SourceLanguage};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use crate::fx::{FxHashMap, FxHashSet};
use syntax::unexpanded::Target;

#[derive(Default)]
pub(in super::super) struct BuildFiles {
    pub(in super::super) files: PathSet,
    pub(in super::super) rerun_inputs: PathSet,
    pub(in super::super) readers: Vec<(PathBuf, Vec<String>)>,
    pub(in super::super) fragments: PathSet,
    pub(in super::super) incomplete: bool,
}

impl BuildFiles {
    pub(super) fn collect<'a>(
        owner: &Path,
        script: &'a Path,
        module_files: &ModuleFiles<'a, '_>,
        parsed: &mut FxHashMap<&'a Path, Option<syntax::Parsed>>,
        sources: &SourceStore,
    ) -> Self {
        let mut build = Self::default();
        let mut visited = FxHashSet::default();
        let mut seen_readers = FxHashSet::default();
        let mut checked_fragments = FxHashSet::default();
        let mut non_expr_failed = FxHashSet::default();
        let mut pending = vec![(script, true, false, None::<PathBuf>)];
        while let Some((file, directory_owned, expr_include, inc_mod_dir)) = pending.pop() {
            build.files.insert(file.to_owned());
            let source = parsed
                .entry(file)
                .or_insert_with(|| super::parse(file, sources));
            let Some(source) = source.as_ref() else {
                if !expr_include {
                    build.incomplete = true;
                    non_expr_failed.insert(file);
                    build.fragments.remove(file);
                } else if checked_fragments.insert(file) {
                    let refs =
                        read_or_record(file, SourceLanguage::Rust, sources).and_then(|src| {
                            syntax::literal_fragment::collect_literal_fragment_refs(&src)
                        });
                    match refs {
                        Some(refs) => {
                            if !non_expr_failed.contains(file) {
                                build.fragments.insert(file.to_owned());
                            }
                            if !refs.is_empty() {
                                build.readers.push((file.to_owned(), refs));
                            }
                        }
                        None => build.incomplete = true,
                    }
                }
                continue;
            };
            if !visited.insert((file, directory_owned, inc_mod_dir.clone())) {
                continue;
            }
            if source.unjudgeable_include || source.unresolved_fixture_read {
                build.incomplete = true;
            }
            if (!source.fixture_refs.is_empty() || !source.rerun_paths.is_empty())
                && seen_readers.insert(file)
            {
                if !source.fixture_refs.is_empty() {
                    build
                        .readers
                        .push((file.to_owned(), source.fixture_refs.clone()));
                }
                if let Some(links) = sources.plan_links.get() {
                    for path in &source.rerun_paths {
                        let path = normalize_path(&owner.join(path));
                        let targets = links.project_walk(&path, false, |link| {
                            build.rerun_inputs.insert(link.to_owned());
                        });
                        build.rerun_inputs.extend(targets);
                    }
                }
            }
            if let Some(dir) = &inc_mod_dir {
                let mod_file = dir.join("mod.rs");
                build.modules(&mod_file, source, module_files, true, &mut pending);
            } else {
                build.modules(file, source, module_files, directory_owned, &mut pending);
            }
            let effective_dir_owned =
                directory_owned || file.file_name().is_some_and(|name| name == "mod.rs");
            for inc in source.includes.iter().filter(|inc| !inc.test_only) {
                let base = if inc.manifest_relative {
                    owner
                } else {
                    file.parent().unwrap_or(file)
                };
                let mut inc_base = if let Some(dir) = &inc_mod_dir {
                    dir.clone()
                } else if effective_dir_owned {
                    file.parent().unwrap_or(file).to_path_buf()
                } else {
                    file.parent()
                        .unwrap_or(file)
                        .join(file.file_stem().unwrap_or_default())
                };
                for seg in &inc.scope {
                    inc_base.push(seg);
                }
                let children = module_files.get_all(&normalize_path(&base.join(&inc.path)));
                if children.is_empty() {
                    build.incomplete = true;
                } else {
                    for child in children.into_iter().map(PathBuf::as_path) {
                        let same_dir = child.parent() == Some(inc_base.as_path());
                        let next_mod_dir = (!same_dir).then_some(inc_base.clone());
                        pending.push((child, same_dir, inc.expr_position, next_mod_dir));
                    }
                }
            }
        }
        build
    }

    fn modules<'a>(
        &mut self,
        file: &Path,
        source: &syntax::Parsed,
        module_files: &ModuleFiles<'a, '_>,
        directory_owned: bool,
        pending: &mut Vec<(&'a Path, bool, bool, Option<PathBuf>)>,
    ) {
        // Block-local and relocated modules have no ordinary name-resolution link.
        let extra = source
            .unexpanded
            .written
            .iter()
            .filter_map(|item| match &item.target {
                Target::Module(module) if item.within.is_none() && !item.quoted => Some(module),
                _ => None,
            });
        for declaration in source.modules.iter().chain(extra).filter(|m| !m.test_only) {
            let children = module_files.declared_files(file, declaration, directory_owned, true);
            let expected = 1 + declaration
                .conditional_paths
                .iter()
                .filter(|(_, test)| !test)
                .count();
            let mut resolved = 0;
            for child in children.into_iter().filter(|child| !child.test_only) {
                if !child.link_alias {
                    resolved += 1;
                }
                pending.push((child.file, child.by_path, false, None));
            }
            if resolved < expected {
                self.incomplete = true;
                super::super::modules::record_missing(
                    file,
                    declaration,
                    directory_owned,
                    module_files.inventory,
                    &mut self.files,
                );
            }
        }
    }
}
