use super::super::manifests::workspace_deps::RustPackageMeta;
use super::super::syntax::Parsed;
use std::path::{Path, PathBuf};

pub(super) struct TargetWalkSeed<'a> {
    pub(super) pkg_dir: &'a Path,
    pub(super) meta: &'a RustPackageMeta,
    pub(super) entry: &'a Path,
    pub(super) flag: &'static str,
    pub(super) name: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RustTestModuleTarget {
    pub package_dir: PathBuf,
    pub package_name: String,
    pub manifest_path: PathBuf,
    pub target_flag: &'static str,
    pub target_name: String,
    pub module_path: Option<String>,
    pub unjudgeable_macro: bool,
    pub features: Vec<String>,
    /// Viable sibling gates needed if dispatch removes the module filter.
    pub(super) whole_target_features: Option<std::sync::Arc<[String]>>,
    pub exact_tests: Vec<String>,
    /// Whether the file, or a module below it, may hold a test.
    pub(in super::super) holds_tests: bool,
}

impl RustTestModuleTarget {
    pub(in super::super) fn widen_for_dispatch(&mut self) {
        self.unjudgeable_macro = true;
        self.module_path = None;
        self.exact_tests.clear();
        if let Some(features) = self.whole_target_features.take() {
            self.features.extend_from_slice(&features);
            self.features.sort();
            self.features.dedup();
        }
    }
}

pub(super) fn target_for_node(
    seed: &TargetWalkSeed<'_>,
    file: &Path,
    segs: &[String],
    in_test_mod: bool,
    parsed: Option<&Parsed>,
) -> Option<RustTestModuleTarget> {
    let is_entry = file == seed.entry;
    let is_test = (is_entry && matches!(seed.flag, "--test" | "--example" | "--bench"))
        || parsed.is_some_and(|p| {
            p.opaque_item
                || p.unjudgeable_include
                || p.test_only
                || p.has_test_functions
                || !p.inline.is_empty()
                || in_test_mod
        });
    if !is_test {
        return None;
    }
    let unjudgeable_macro =
        parsed.is_some_and(|p| p.unjudgeable_test_macro || p.unjudgeable_include);
    // A file can own sibling tests through external modules, include! or
    // ordinary inline modules. Only a sole, closed test module proves a filter.
    let single_inline = parsed.and_then(|p| match p.inline.as_slice() {
        [s] if s.parent.is_empty()
            && p.modules.is_empty()
            && p.includes.is_empty()
            && p.inline_modules.len() == 1
            && !p.has_test_functions =>
        {
            Some(s.name.as_str())
        }
        _ => None,
    });
    let module_path = if seed.flag == "--bench"
        || unjudgeable_macro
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
        features: seed.meta.features.required(seed.flag, seed.name).to_vec(),
        whole_target_features: None,
        exact_tests: Vec::new(),
        holds_tests: true,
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
