use super::{relative_path, BTreeSet, CargoPlanView, DiscoveredTests, Path, PathBuf, PathSet};
use no_mistakes_core::codebase::dependencies::graph::rust_test_facts::RustTestFacts;
use std::collections::BTreeMap;

pub fn warning(view: &CargoPlanView, file: &str) -> no_mistakes_core::tests::Warning {
    let mut warning = no_mistakes_core::tests::plan_finish::unresolved_cargo_target(file);
    if let Some(features) = view.missing_features.get(file) {
        warning.message = format!("Cargo skips `{file}` because workspace tests do not enable the required features `{features}`. Check the feature declarations in Cargo.toml.");
    }
    warning
}

pub fn bench_skipped_warning(file: &str) -> no_mistakes_core::tests::Warning {
    no_mistakes_core::tests::Warning {
        r#type: "cargo-bench-skipped".into(),
        message: format!(
            "Cargo skipped `{file}` because it belongs only to a benchmark target (`[[bench]]` or `benches/` without `test = true`), which does not run under `cargo test` or `cargo nextest`. Set `test = true` on the `[[bench]]` target in Cargo.toml or run `cargo bench` directly if it should run."
        ),
        file: file.to_owned(),
        line: None,
    }
}

pub(in crate::configured_plan) fn append_bench_skipped_warnings<'a>(
    root: &Path,
    facts: &RustTestFacts,
    files: impl Iterator<Item = &'a PathBuf>,
    selected: &BTreeMap<PathBuf, no_mistakes_core::tests::SelectedTest>,
    warnings: &mut Vec<no_mistakes_core::tests::Warning>,
) {
    let mut seen = BTreeSet::new();
    for path in files {
        if !facts.is_bench_only(path) {
            continue;
        }
        let rel = relative_path(root, path);
        let traced = selected
            .values()
            .any(|test| test.reasons.iter().any(|why| why.changed_file == rel));
        if !traced && seen.insert(rel.clone()) {
            warnings.push(bench_skipped_warning(&rel));
        }
    }
}

pub(super) fn disabled(
    root: &Path,
    facts: &RustTestFacts,
    base: &DiscoveredTests,
    changes: &[PathBuf],
) -> (PathSet, BTreeSet<String>, BTreeMap<String, String>) {
    let mut disabled = PathSet::default();
    let mut missing = BTreeMap::new();
    for package in facts.workspace_deps.packages.values() {
        for target in package.targets.iter().filter(|t| !t.enabled) {
            disabled.insert(target.entry.clone());
            let features = package.features.missing(target.flag, &target.name);
            if !features.is_empty() {
                missing.insert(relative_path(root, &target.entry), features);
            }
        }
    }
    for file in changes {
        if facts.explicit_test_helper(file) && !facts.test_module_targets.contains_key(file) {
            let entries = facts.integration_entries(file);
            let features = entries
                .map(|entry| missing.get(&relative_path(root, entry)))
                .collect::<Option<Vec<_>>>()
                .and_then(|values| values.into_iter().min().cloned());
            if let Some(features) = features {
                disabled.insert(file.clone());
                missing.insert(relative_path(root, file), features);
            }
        }
    }
    for (file, feature) in &facts.disabled_features {
        disabled.insert(file.clone());
        missing.insert(relative_path(root, file), feature.clone());
    }
    let disabled_paths = changes
        .iter()
        .filter(|path| disabled.contains(*path) && !facts.test_module_targets.contains_key(*path))
        .filter(|path| {
            facts.disabled_features.contains_key(*path)
                || base.targets_by_path.get(*path).is_some_and(Vec::is_empty)
                || (facts.explicit_test_helper(path) || facts.explicit_test(path))
                    && missing.contains_key(&relative_path(root, path))
        })
        .map(|path| relative_path(root, path))
        .collect();
    (disabled, disabled_paths, missing)
}
