use super::super::config::{ConfigValue, SvelteKitConfig};
use super::super::routes::{has_dot_dir, route_matchers};
use no_mistakes_ts_facts::path_norm::normalize_path;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[path = "layouts_entries.rs"]
mod entries;
use entries::index_matcher_file;
pub(super) use entries::{is_params_entry, module_stem, resolve_entry};

#[derive(Default)]
pub(super) struct ParamIndex {
    unreadable_dir: bool,
    known_dir: Option<PathBuf>,
    params_entries: Vec<PathBuf>,
    by_stem: HashMap<String, Vec<PathBuf>>,
}

impl ParamIndex {
    pub(super) fn build(
        package_root: &Path,
        config: &SvelteKitConfig,
        all_files: &HashSet<PathBuf>,
    ) -> Self {
        let module_exts = config.module_extensions();
        let mod_unreadable = config.module_extensions_unreadable();
        let mut index = Self::default();
        match config.effective_params_dir() {
            ConfigValue::Known(rel) => {
                let params_dir = normalize_path(&package_root.join(rel));
                if mod_unreadable {
                    let parent = params_dir.parent().map(Path::to_path_buf);
                    for file in all_files {
                        let norm = normalize_path(file);
                        if !(norm.starts_with(&params_dir) || parent.as_deref() == norm.parent()) {
                            continue;
                        }
                        if is_params_entry(&params_dir, &norm, &module_exts, true) {
                            index.params_entries.push(norm);
                        } else if let Ok(rel_file) = norm.strip_prefix(&params_dir) {
                            index_matcher_file(
                                &mut index.by_stem,
                                rel_file,
                                &norm,
                                &module_exts,
                                true,
                            );
                        }
                    }
                    index.params_entries.sort();
                }
                index.known_dir = Some(params_dir);
            }
            ConfigValue::Unreadable(_) => {
                index.unreadable_dir = true;
                for file in all_files {
                    let norm = normalize_path(file);
                    let Ok(rel) = norm.strip_prefix(package_root) else {
                        continue;
                    };
                    if has_dot_dir(rel) {
                        continue;
                    }
                    let Some(stem) = module_stem(&norm, &module_exts, mod_unreadable) else {
                        continue;
                    };
                    if stem == "params"
                        || rel
                            .parent()
                            .is_some_and(|p| p.components().any(|c| c.as_os_str() == "params"))
                    {
                        index.params_entries.push(norm.clone());
                    }
                    index_matcher_file(
                        &mut index.by_stem,
                        rel,
                        &norm,
                        &module_exts,
                        mod_unreadable,
                    );
                }
                index.params_entries.sort();
                for files in index.by_stem.values_mut() {
                    files.sort();
                }
            }
            ConfigValue::Absent => {}
        }
        index
    }

    pub(super) fn collect_for_route(
        &self,
        relative_dir: &Path,
        config: &SvelteKitConfig,
        all_files: &HashSet<PathBuf>,
        out: &mut Vec<PathBuf>,
    ) {
        let matchers = route_matchers(relative_dir);
        if matchers.is_empty() {
            return;
        }
        if self.unreadable_dir || config.module_extensions_unreadable() {
            if self.unreadable_dir || self.known_dir.is_some() {
                out.extend(self.params_entries.iter().cloned());
                for name in matchers {
                    if let Some(files) = self.by_stem.get(&name) {
                        out.extend(files.iter().cloned());
                    }
                }
            }
            return;
        }
        let Some(params_dir) = &self.known_dir else {
            return;
        };
        let module_exts = config.module_extensions();
        if let Some(kit3) = resolve_entry(params_dir, &module_exts, all_files) {
            out.push(kit3);
        }
        for name in matchers {
            if let Some(kit2) = resolve_entry(&params_dir.join(name), &module_exts, all_files) {
                out.push(kit2);
            }
        }
    }

    pub(super) fn collect_all_for_root(
        &self,
        package_root: &Path,
        all_files: &HashSet<PathBuf>,
        out: &mut Vec<PathBuf>,
    ) {
        out.extend(self.params_entries.iter().cloned());
        if !self.unreadable_dir {
            return;
        }
        for file in all_files {
            let norm = normalize_path(file);
            if let Ok(rel) = norm.strip_prefix(package_root) {
                for name in route_matchers(rel.parent().unwrap_or_else(|| Path::new(""))) {
                    if let Some(files) = self.by_stem.get(&name) {
                        out.extend(files.iter().cloned());
                    }
                }
            }
        }
    }
}
