use super::RULE_ID;
use crate::codebase::ts_source::SourceStore;
use anyhow::{ensure, Context, Result};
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

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[test]
fn baseline_errors_distinguish_a_missing_root_from_malformed_json() {
    use crate::codebase::ts_source::FileInventory;
    use std::sync::Arc;

    let root = crate::test_support::rule_fixture_root("postgres-catalog-counts");
    let file = Path::new("invalid-baseline/malformed.json");
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[
        RepoPath::resolve_os_path(&root, "invalid-baseline/malformed.json"),
    ])));

    let missing_root = read(
        &RepoPath::resolve_os_path(&root, "missing-root"),
        &sources,
        file,
    )
    .unwrap_err();
    assert_eq!(missing_root.to_string(), "resolve repository root");

    let malformed = read(&root, &sources, file).unwrap_err();
    assert!(malformed
        .to_string()
        .starts_with("read postgres-catalog-counts baseline invalid-baseline"));
    assert!(format!("{malformed:#}").contains("line 1 column"));
}
