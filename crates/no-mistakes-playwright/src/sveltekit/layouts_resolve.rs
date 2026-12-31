use super::super::config::{ConfigValue, SvelteKitConfig};
use super::super::routes::route_matchers;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(super) fn collect_param_matchers(
    relative_dir: &Path,
    package_root: &Path,
    config: &SvelteKitConfig,
    all_files: &HashSet<PathBuf>,
    out: &mut Vec<PathBuf>,
) {
    let matchers = route_matchers(relative_dir);
    if matchers.is_empty() {
        return;
    }
    let ConfigValue::Known(rel_params) = config.effective_params_dir() else {
        return;
    };
    let params_dir = package_root.join(rel_params);
    let module_exts = config.module_extensions();
    if let Some(kit3) = resolve_entry(&params_dir, &module_exts, all_files) {
        out.push(kit3);
    }
    for name in matchers {
        if let Some(kit2) = resolve_entry(&params_dir.join(name), &module_exts, all_files) {
            out.push(kit2);
        }
    }
}

pub(super) fn is_params_entry(params_dir: &Path, file: &Path, module_exts: &[&str]) -> bool {
    let Some(name) = params_dir.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    if module_exts.iter().any(|ext| name.ends_with(ext)) && file == params_dir {
        return true;
    }
    module_exts.iter().any(|ext| {
        let direct = PathBuf::from(format!("{}{ext}", params_dir.display()));
        file == direct || file == params_dir.join(format!("index{ext}"))
    })
}

pub(super) fn find_reset_target(
    dir: &Path,
    prefix: &str,
    comp_exts: &[&str],
    all_files: &HashSet<PathBuf>,
) -> Option<String> {
    let mut matches: Vec<_> = all_files
        .iter()
        .filter(|file| file.parent() == Some(dir))
        .filter_map(|file| {
            let name = file.file_name()?.to_str()?;
            let ext = comp_exts.iter().find(|ext| name.ends_with(**ext))?;
            let stem = &name[..name.len() - ext.len()];
            stem.strip_prefix(prefix).map(str::to_string)
        })
        .collect();
    matches.sort();
    matches.into_iter().next()
}

pub(super) fn resolve_entry(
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
