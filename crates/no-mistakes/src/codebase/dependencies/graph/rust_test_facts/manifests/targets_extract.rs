use super::super::default_features::{default_features, runnable};
use super::workspace_deps::RustManifestTarget;
use super::Package;
use crate::codebase::dependencies::graph::rust_test_facts::default_features::ConditionalTargets;
use crate::codebase::ts_resolver::normalize_path;
use crate::fx::PathSet;
use std::path::Path;

pub(super) fn extract_manifest_targets(
    directory: &Path,
    name: &str,
    package: Option<&Package>,
    files: &PathSet,
    raw: &toml::Value,
) -> (Vec<RustManifestTarget>, ConditionalTargets) {
    let mut out = Vec::new();
    let (active, conditional) = default_features(raw);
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
    let add_entries = |out: &mut Vec<RustManifestTarget>, key: &str, flag: &'static str| {
        if let Some(items) = raw.get(key).and_then(toml::Value::as_array) {
            for item in items {
                let Some(tname) = item.get("name").and_then(toml::Value::as_str) else {
                    continue;
                };
                let rel = item.get("path").and_then(toml::Value::as_str);
                let enabled = runnable(item, &active);
                let entry = rel
                    .map(|p| normalize_path(&directory.join(p)))
                    .unwrap_or_else(|| {
                        let base = if flag == "--bin" { "src/bin" } else { "tests" };
                        let flat = directory.join(base).join(format!("{tname}.rs"));
                        if files.contains(&flat) {
                            flat
                        } else if flag == "--bin" && tname == name {
                            directory.join("src").join("main.rs")
                        } else {
                            directory.join(base).join(tname).join("main.rs")
                        }
                    });
                if files.contains(&entry) {
                    out.push(RustManifestTarget {
                        entry,
                        flag,
                        name: tname.to_string(),
                        enabled,
                    });
                }
            }
        }
    };
    add_entries(&mut out, "test", "--test");
    add_entries(&mut out, "bin", "--bin");
    let main_entry = directory.join("src").join("main.rs");
    // Use the edition-aware discovery decision even when a bench owns main.rs.
    let autobins = package.is_some_and(|pkg| {
        pkg.automatic_targets.contains(&("src/bin", true))
            && !pkg.displaced_targets.contains(&main_entry)
    });
    if autobins && files.contains(&main_entry) && !out.iter().any(|t| t.entry == main_entry) {
        out.push(RustManifestTarget {
            entry: main_entry,
            flag: "--bin",
            name: name.to_string(),
            enabled: true,
        });
    }
    add_benches(&mut out, directory, name, package, files, raw, &active);
    (out, conditional)
}

fn add_benches(
    out: &mut Vec<RustManifestTarget>,
    directory: &Path,
    name: &str,
    package: Option<&Package>,
    files: &PathSet,
    raw: &toml::Value,
    active: &std::collections::BTreeSet<&str>,
) {
    // Benchmarks participate in cargo test only by explicit opt-in. Share
    // discovery's edition-aware path precedence, including src/bench.rs.
    for item in raw
        .get("bench")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
    {
        if item.get("test").and_then(toml::Value::as_bool) != Some(true) {
            continue;
        }
        let Some(bench) = item.get("name").and_then(toml::Value::as_str) else {
            continue;
        };
        let target = super::Target {
            name: Some(bench.to_owned()),
            path: item
                .get("path")
                .and_then(toml::Value::as_str)
                .map(Into::into),
            edition: None,
        };
        let legacy = package.is_some_and(|pkg| pkg.legacy);
        for entry in super::target_sources(directory, "benches", name, target, legacy, false, files)
        {
            if files.contains(&entry) {
                out.push(RustManifestTarget {
                    entry,
                    flag: "--bench",
                    name: bench.to_owned(),
                    enabled: runnable(item, active),
                });
            }
        }
    }
}
