use super::rust_mod_files::ExternalModDecl;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RustModuleRootKind {
    TargetRoot,
    Submodule,
    Standalone,
}

pub(super) fn candidate_paths(
    current_file: &Path,
    inline_mod_trail: &[String],
    module: &ExternalModDecl,
    allow_root_fallback: bool,
    is_dir_root_file: bool,
) -> Vec<(PathBuf, bool)> {
    let Some(dir) = current_file.parent() else {
        return Vec::new();
    };
    let stem = current_file.file_stem().and_then(|s| s.to_str());
    if let Some(explicit) = &module.explicit_path {
        return explicit_candidates(
            dir,
            stem,
            inline_mod_trail,
            explicit,
            allow_root_fallback,
            is_dir_root_file,
        );
    }
    implicit_candidates(
        dir,
        stem,
        inline_mod_trail,
        &module.ident,
        allow_root_fallback,
        is_dir_root_file,
    )
}

fn explicit_candidates(
    dir: &Path,
    stem: Option<&str>,
    inline_mod_trail: &[String],
    explicit: &str,
    allow_root_fallback: bool,
    is_dir_root_file: bool,
) -> Vec<(PathBuf, bool)> {
    if inline_mod_trail.is_empty() || is_dir_root_file {
        return vec![(
            push_trail(dir.to_path_buf(), inline_mod_trail).join(explicit),
            true,
        )];
    }
    let mut candidates = Vec::new();
    if let Some(stem) = stem {
        candidates.push((
            push_trail(dir.join(stem), inline_mod_trail).join(explicit),
            true,
        ));
    }
    if allow_root_fallback {
        candidates.push((
            push_trail(dir.to_path_buf(), inline_mod_trail).join(explicit),
            true,
        ));
    }
    candidates
}

fn implicit_candidates(
    dir: &Path,
    stem: Option<&str>,
    inline_mod_trail: &[String],
    name: &str,
    allow_root_fallback: bool,
    is_dir_root_file: bool,
) -> Vec<(PathBuf, bool)> {
    let mut bases = Vec::new();
    if !is_dir_root_file {
        if let Some(stem) = stem {
            bases.push(push_trail(dir.join(stem), inline_mod_trail));
        }
    }
    if is_dir_root_file || allow_root_fallback {
        bases.push(push_trail(dir.to_path_buf(), inline_mod_trail));
    }
    let mut candidates = Vec::new();
    for base in bases {
        candidates.push((base.join(format!("{name}.rs")), false));
        candidates.push((base.join(name).join("mod.rs"), true));
    }
    candidates
}

fn push_trail(mut base: PathBuf, trail: &[String]) -> PathBuf {
    for segment in trail {
        base.push(segment);
    }
    base
}

// These are hints for choosing Cargo targets. Only the forward traversal
// knows the actual directory mode and can establish a module location.
impl super::RustFileFacts {
    pub fn possible_mounts(&self, file: &Path) -> Vec<PathBuf> {
        let mut paths = Vec::new();
        collect_paths(&self.module, file, &mut Vec::new(), &mut paths);
        paths
    }
}

fn collect_paths(
    facts: &super::rust_mod_files::RustModuleFacts,
    file: &Path,
    trail: &mut Vec<String>,
    paths: &mut Vec<PathBuf>,
) {
    for module in &facts.external_mods {
        if module.explicit_path.is_some() {
            for (candidate, _) in candidate_paths(file, trail, module, true, false) {
                paths.push(super::rust_mod_files::normalize_module_path(&candidate));
            }
        }
    }
    for (step, child) in &facts.inline_mods {
        trail.push(step.ident.clone());
        collect_paths(child, file, trail, paths);
        trail.pop();
    }
}
