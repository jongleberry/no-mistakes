use super::{
    CargoTargetRoots, RustModuleContexts, RustModuleLoadError, RustModuleRootKind, SourceStore,
};
use no_mistakes_rules_testing::test_no_skips::RustModuleFactsLoader;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) fn collect(
    targets: &CargoTargetRoots,
    selected: &[PathBuf],
    files: &[PathBuf],
    sources: &SourceStore,
    contexts: &mut RustModuleContexts,
    load: RustModuleFactsLoader<'_>,
) {
    let candidates: Vec<_> = selected
        .iter()
        .filter(|path| {
            is_rust(path)
                && sources
                    .rust_test_skip_facts(path)
                    .is_ok_and(|facts| facts.has_skip_candidates())
        })
        .collect();
    if candidates.is_empty() {
        return;
    }
    let owners = mounting_packages(targets, files, sources, &candidates);
    let mut errors = BTreeMap::<_, Vec<String>>::new();
    for path in files.iter().filter(|path| is_rust(path)) {
        let owner = targets.owner(path);
        if !owners.contains(owner) || targets.target_kind(path) != RustModuleRootKind::TargetRoot {
            continue;
        }
        let failures = errors.entry(owner).or_default();
        match sources.rust_test_skip_facts(path) {
            Ok(facts) => contexts.add_target(path, &facts, load, failures),
            Err(error) => {
                let relative = path.strip_prefix(owner).unwrap_or(path).display();
                failures.push(match error {
                    RustModuleLoadError::Read(msg) => {
                        format!("failed to read Rust target `{relative}`: {msg}")
                    }
                    RustModuleLoadError::Parse(msg) => {
                        format!("failed to parse Rust target `{relative}`: {msg}")
                    }
                });
            }
        }
    }
    for path in candidates {
        let Some(reason) = errors
            .get(targets.owner(path))
            .and_then(|errors| errors.first())
        else {
            continue;
        };
        if let Ok(facts) = sources.rust_test_skip_facts(path) {
            contexts.add_unmounted(path, &facts, targets.classify(path), reason.clone(), load);
        }
    }
}

fn is_rust(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext == "rs")
}

fn mounting_packages<'a>(
    targets: &'a CargoTargetRoots,
    files: &'a [PathBuf],
    sources: &SourceStore,
    candidates: &[&'a PathBuf],
) -> BTreeSet<&'a Path> {
    // A sibling package can mount a file without declaring a dependency.
    // Index explicit paths without traversing unrelated module trees. A path
    // mount is a directory root, so it can also contain implicit descendants.
    let mut incoming = BTreeMap::<PathBuf, Vec<&Path>>::new();
    for path in files.iter().filter(|path| is_rust(path)) {
        // `rustc` cannot compile an unreadable file to mount a sibling crate; same-package targets report in `collect`.
        // ast-grep-ignore: no-discarded-source-read
        if !sources
            .read_path(path)
            .is_ok_and(|s| s.contains("path") && s.contains("mod") && s.contains('#'))
        {
            continue;
        }
        if let Ok(facts) = sources.rust_test_skip_facts(path) {
            for mounted in facts.possible_mounts(path) {
                if let Some(dir) = mounted.parent() {
                    incoming.entry(dir.to_owned()).or_default().push(path);
                }
            }
        }
    }
    let mut owners = BTreeSet::new();
    let mut pending: Vec<_> = candidates.iter().map(|path| path.as_path()).collect();
    while let Some(file) = pending.pop() {
        owners.insert(targets.owner(file));
        for dir in file.ancestors().skip(1) {
            if let Some(parents) = incoming.remove(dir) {
                pending.extend(parents);
            }
        }
    }
    owners
}

pub(super) fn manifest_gap(
    root: &Path,
    targets: Option<&CargoTargetRoots>,
    path: &Path,
) -> Option<String> {
    if !is_rust(path) {
        return None;
    }
    let (manifest, err) = targets?.manifest_error(path)?;
    Some(format!(
        "failed to read Cargo manifest `{}`: {err}",
        no_mistakes_core::codebase::ts_source::relative_slash_path(root, manifest)
    ))
}
