use super::super::config::{ConfigValue, SvelteKitConfig};
use super::resolve::{is_params_entry, module_stem, resolve_entry, ParamIndex};
use no_mistakes_ts_facts::path_norm::normalize_path;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub fn collect_hook_files(
    package_root: &Path,
    config: &SvelteKitConfig,
    all_files: &HashSet<PathBuf>,
    include_client: bool,
) -> Vec<PathBuf> {
    let (server, client, universal) = config.effective_hooks();
    let module_exts = config.module_extensions();
    let mod_unreadable = config.module_extensions_unreadable();
    let mut out = Vec::new();
    let mut any_unreadable = false;
    let mut add = |val: ConfigValue<String>| match val {
        ConfigValue::Known(rel) => {
            if let Some(found) = resolve_entry(&package_root.join(&rel), &module_exts, all_files) {
                out.push(found);
            } else if mod_unreadable {
                let target = normalize_path(&package_root.join(rel));
                out.extend(
                    all_files
                        .iter()
                        .filter(|f| {
                            let norm = normalize_path(f);
                            module_stem(&norm, &module_exts, true).is_some_and(|stem| {
                                (norm.parent() == target.parent()
                                    && target.file_name().and_then(|n| n.to_str()) == Some(stem))
                                    || (norm.parent() == Some(target.as_path()) && stem == "index")
                            })
                        })
                        .cloned(),
                );
            }
        }
        ConfigValue::Unreadable(_) => any_unreadable = true,
        ConfigValue::Absent => {}
    };
    add(server);
    add(universal);
    if include_client {
        add(client);
    }
    if any_unreadable {
        for file in all_files {
            if !file.starts_with(package_root) {
                continue;
            }
            if let Some(stem) = module_stem(file, &module_exts, mod_unreadable) {
                if stem == "hooks.server"
                    || stem == "hooks"
                    || (include_client && stem == "hooks.client")
                {
                    out.push(file.clone());
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

pub fn collect_root_hooks_and_params(
    package_root: &Path,
    config: &SvelteKitConfig,
    all_files: &HashSet<PathBuf>,
) -> Vec<PathBuf> {
    let package_root = normalize_path(package_root);
    let mut out = collect_hook_files(&package_root, config, all_files, true);
    let module_exts = config.module_extensions();
    let mod_unreadable = config.module_extensions_unreadable();
    match config.effective_params_dir() {
        ConfigValue::Known(rel) => {
            let params_dir = package_root.join(rel);
            for file in all_files {
                if file.starts_with(&params_dir)
                    || is_params_entry(&params_dir, file, &module_exts, mod_unreadable)
                {
                    out.push(file.clone());
                }
            }
        }
        ConfigValue::Unreadable(_) => {
            let params = ParamIndex::build(&package_root, config, all_files);
            params.collect_all_for_root(&package_root, all_files, &mut out);
        }
        ConfigValue::Absent => {}
    }
    out.sort();
    out.dedup();
    out
}
