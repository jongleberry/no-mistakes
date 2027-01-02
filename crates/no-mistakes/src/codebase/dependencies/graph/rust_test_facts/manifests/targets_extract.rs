use super::super::default_features::runnable;
use super::workspace_deps::{RustManifestTarget, RustPackageMeta};
use super::Package;
use crate::fx::{FxHashMap, PathSet};
use std::path::{Path, PathBuf};

/// Marks the packages with a binary. `[[bin]]` and `src/main.rs` are among the
/// targets; automatic `src/bin` files are not, so they are found in the files.
pub(super) fn record_binaries(
    metas: &mut FxHashMap<PathBuf, RustPackageMeta>,
    packages: &FxHashMap<PathBuf, Package>,
    files: &PathSet,
) {
    for meta in metas.values_mut() {
        meta.has_binary = meta.targets.iter().any(|target| target.flag == "--bin");
    }
    for file in files {
        let owner = file.ancestors().find_map(|dir| packages.get_key_value(dir));
        let automatic =
            owner.filter(|(dir, package)| package.inferred_directory(file, dir) == Some("src/bin"));
        if let Some(meta) = automatic.and_then(|(dir, _)| metas.get_mut(dir)) {
            meta.has_binary = true;
        }
    }
}

pub(super) fn extract_manifest_targets(
    directory: &Path,
    name: &str,
    package: Option<&Package>,
    files: &PathSet,
    raw: &toml::Value,
    features: &mut super::workspace_deps::features::Features,
    active: &std::collections::BTreeSet<&str>,
) -> Vec<RustManifestTarget> {
    let mut out = Vec::new();
    if let Some(lib) = package
        .and_then(|pkg| pkg.library.as_ref())
        .filter(|lib| files.contains(*lib))
    {
        let enabled = raw
            .get("lib")
            .and_then(|v| v.get("test"))
            .and_then(toml::Value::as_bool)
            != Some(false);
        out.push(RustManifestTarget {
            entry: lib.clone(),
            flag: "--lib",
            name: name.to_string(),
            enabled,
        });
    }
    // Use the same path precedence as root discovery, including Rust 2015
    // fallbacks when more than one conventional entry exists.
    let legacy = package.is_some_and(|pkg| pkg.legacy);
    let has_library = raw.get("lib").is_some() || !out.is_empty();
    let mut add_entries =
        |out: &mut Vec<RustManifestTarget>, key: &str, base: &str, flag: &'static str| {
            for item in raw
                .get(key)
                .and_then(toml::Value::as_array)
                .into_iter()
                .flatten()
            {
                if matches!(flag, "--bench" | "--example")
                    && item.get("test").and_then(toml::Value::as_bool) != Some(true)
                {
                    continue;
                }
                let Some(tname) = item.get("name").and_then(toml::Value::as_str) else {
                    continue;
                };
                features.record(flag, tname, item);
                let target = super::Target {
                    name: Some(tname.to_owned()),
                    path: item
                        .get("path")
                        .and_then(toml::Value::as_str)
                        .map(Into::into),
                    edition: None,
                    test: None,
                };
                for entry in
                    super::target_sources(directory, base, name, target, legacy, has_library, files)
                {
                    if files.contains(&entry) {
                        out.push(RustManifestTarget {
                            entry,
                            flag,
                            name: tname.to_owned(),
                            enabled: runnable(item, active),
                        });
                    }
                }
            }
        };
    add_entries(&mut out, "test", "tests", "--test");
    add_entries(&mut out, "bin", "src/bin", "--bin");
    let main_entry = directory.join("src").join("main.rs");
    // Use the edition-aware discovery decision even when a bench owns main.rs.
    let autobins = package.is_some_and(|pkg| {
        pkg.automatic_targets.contains(&("src/bin", true))
            && !pkg.displaced_targets.contains(&main_entry)
    });
    if autobins && files.contains(&main_entry) {
        out.push(RustManifestTarget {
            entry: main_entry,
            flag: "--bin",
            name: name.to_string(),
            enabled: true,
        });
    }
    add_entries(&mut out, "example", "examples", "--example");
    add_entries(&mut out, "bench", "benches", "--bench");
    out
}
