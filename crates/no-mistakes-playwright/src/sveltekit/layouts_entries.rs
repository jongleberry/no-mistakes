use crate::sveltekit::routes::is_ignored_route_artifact;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub(super) fn index_matcher_file(
    by_stem: &mut HashMap<String, Vec<PathBuf>>,
    rel: &Path,
    file: &Path,
    module_exts: &[&str],
    mod_unreadable: bool,
) {
    let Some(stem) = module_stem(file, module_exts, mod_unreadable) else {
        return;
    };
    by_stem
        .entry(stem.to_string())
        .or_default()
        .push(file.to_path_buf());
    if stem == "index" {
        if let Some(dir_name) = rel
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
        {
            by_stem
                .entry(dir_name.to_string())
                .or_default()
                .push(file.to_path_buf());
        }
    }
}

pub(in crate::sveltekit::layouts) fn module_stem<'a>(
    file: &'a Path,
    module_exts: &[&str],
    mod_unreadable: bool,
) -> Option<&'a str> {
    let name = file.file_name()?.to_str()?;
    if is_ignored_route_artifact(name) {
        return None;
    }
    if let Some(ext) = module_exts.iter().find(|ext| name.ends_with(**ext)) {
        return Some(&name[..name.len() - ext.len()]);
    }
    if !mod_unreadable {
        return None;
    }
    let (stem, ext) = name.rsplit_once('.')?;
    if stem.is_empty()
        || ext.is_empty()
        || matches!(
            ext,
            "md" | "txt" | "json" | "yml" | "yaml" | "toml" | "css" | "html" | "lock" | "svelte"
        )
    {
        return None;
    }
    Some(stem)
}

pub(in crate::sveltekit::layouts) fn is_params_entry(
    params_dir: &Path,
    file: &Path,
    module_exts: &[&str],
    mod_unreadable: bool,
) -> bool {
    let Some(name) = params_dir.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    if module_exts.iter().any(|ext| name.ends_with(ext)) && file == params_dir {
        return true;
    }
    if let Some(stem) = module_stem(file, module_exts, mod_unreadable) {
        if file.parent() == params_dir.parent() && stem == name {
            return true;
        }
        if file.parent() == Some(params_dir) && stem == "index" {
            return true;
        }
    }
    false
}

pub(in crate::sveltekit::layouts) fn resolve_entry(
    base: &Path,
    module_exts: &[&str],
    all_files: &HashSet<PathBuf>,
) -> Option<PathBuf> {
    let name = base.file_name()?.to_str()?;
    if module_exts.iter().any(|ext| name.ends_with(ext)) && all_files.contains(base) {
        return Some(base.to_path_buf());
    }
    for ext in module_exts {
        let direct = PathBuf::from(format!("{}{ext}", base.display()));
        if all_files.contains(&direct) {
            return Some(direct);
        }
    }
    for ext in module_exts {
        let index = base.join(format!("index{ext}"));
        if all_files.contains(&index) {
            return Some(index);
        }
    }
    None
}
