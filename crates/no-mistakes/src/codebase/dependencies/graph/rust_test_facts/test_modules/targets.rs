use super::super::syntax::Parsed;
use super::{RustTestModuleTarget, TargetWalkSeed};
use std::path::Path;

pub(super) fn target_for_node(
    seed: &TargetWalkSeed<'_>,
    file: &Path,
    segs: &[String],
    in_test_mod: bool,
    parsed: Option<&Parsed>,
) -> Option<RustTestModuleTarget> {
    let is_entry = file == seed.entry;
    let is_test = (is_entry && seed.flag == "--test")
        || parsed.is_some_and(|p| {
            p.test_only || p.has_test_functions || !p.inline.is_empty() || in_test_mod
        });
    if !is_test {
        return None;
    }
    let unjudgeable_macro = parsed.is_some_and(|p| p.unjudgeable_test_macro);
    let single_inline = parsed.and_then(|p| match p.inline.as_slice() {
        [s] if s.parent.is_empty() => Some(s.name.as_str()),
        _ => None,
    });
    let module_path = if unjudgeable_macro
        || (is_entry && parsed.is_some_and(|p| p.has_test_functions))
    {
        None
    } else if is_entry {
        single_inline.map(str::to_string)
    } else if !segs.is_empty() {
        let prefix = segs.join("::");
        let nested = parsed.is_some_and(|p| !p.has_test_functions && !p.test_only && !in_test_mod);
        Some(
            single_inline
                .filter(|_| nested)
                .map_or(prefix.clone(), |n| format!("{prefix}::{n}")),
        )
    } else {
        None
    };
    Some(RustTestModuleTarget {
        package_dir: seed.pkg_dir.to_path_buf(),
        package_name: seed.meta.name.clone(),
        manifest_path: seed.meta.manifest_path.clone(),
        target_flag: seed.flag,
        target_name: seed.name.to_string(),
        module_path,
        unjudgeable_macro,
    })
}

pub(super) fn inferred_target_name(file: &Path, pkg_dir: &Path, kind: &str) -> Option<String> {
    let base = if kind == "tests" {
        pkg_dir.join("tests")
    } else {
        pkg_dir.join("src").join("bin")
    };
    let rel = file.strip_prefix(&base).ok()?;
    let parts: Vec<_> = rel.components().collect();
    match parts.as_slice() {
        [_] if file.extension().is_some_and(|e| e == "rs") => {
            file.file_stem()?.to_str().map(str::to_string)
        }
        [folder, _] if file.file_name().is_some_and(|n| n == "main.rs") => {
            folder.as_os_str().to_str().map(str::to_string)
        }
        _ => None,
    }
}
