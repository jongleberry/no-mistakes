use super::RULE_ID;
use anyhow::{ensure, Context, Result};
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_invocation::RepoPath;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

type Baseline = BTreeMap<String, BTreeSet<String>>;

pub(super) fn read(root: &Path, sources: &SourceStore, file: &Path) -> Result<Baseline> {
    let root = root.canonicalize().context("resolve repository root")?;
    let context = || format!("read {RULE_ID} baseline {}", file.display());
    let path = RepoPath::resolve_native_path(&root, file)
        .canonicalize()
        .with_context(context)?;
    ensure!(
        path.starts_with(&root) && path.is_file(),
        "{RULE_ID} baseline must be a file within the repository"
    );
    let json = sources.parse_json_path(&path).with_context(context)?;
    let shapes =
        BTreeMap::<String, Vec<String>>::deserialize(json.as_ref()).with_context(context)?;
    shapes
        .into_iter()
        .map(|(shape, names)| {
            let unique: BTreeSet<_> = names.iter().cloned().collect();
            ensure!(
                !shape.trim().is_empty()
                    && names.len() == unique.len()
                    && !names.iter().any(|name| name.trim().is_empty()),
                "{RULE_ID} baseline {}: invalid object keys in shape {shape:?}",
                file.display()
            );
            Ok((shape, unique))
        })
        .collect()
}

#[cfg(test)]
#[path = "baseline_tests.rs"]
mod baseline_tests;
