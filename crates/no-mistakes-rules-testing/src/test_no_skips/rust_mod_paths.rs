use super::rust_mod_files::ExternalModDecl;
use std::path::{Path, PathBuf};

pub(super) fn is_root_dir_file(path: &Path) -> bool {
    matches!(
        path.file_stem().and_then(|s| s.to_str()),
        Some("mod" | "lib" | "main")
    ) || matches!(
        path.parent()
            .and_then(|dir| dir.file_name())
            .and_then(|name| name.to_str()),
        Some("tests" | "examples" | "benches" | "bin")
    )
}

pub(super) fn candidate_paths(
    current_file: &Path,
    inline_mod_trail: &[String],
    module: &ExternalModDecl,
    is_root_file: bool,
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
            is_root_file,
            is_dir_root_file,
        );
    }
    implicit_candidates(
        dir,
        stem,
        inline_mod_trail,
        &module.ident,
        is_root_file,
        is_dir_root_file,
    )
}

fn explicit_candidates(
    dir: &Path,
    stem: Option<&str>,
    inline_mod_trail: &[String],
    explicit: &str,
    is_root_file: bool,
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
    if is_root_file {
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
    is_root_file: bool,
    is_dir_root_file: bool,
) -> Vec<(PathBuf, bool)> {
    let mut bases = Vec::new();
    if !is_dir_root_file {
        if let Some(stem) = stem {
            bases.push(push_trail(dir.join(stem), inline_mod_trail));
        }
    }
    if is_dir_root_file || is_root_file {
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
