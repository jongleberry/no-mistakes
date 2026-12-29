use super::{LockInventoryBaseline, RULE_ID};
use anyhow::{anyhow, ensure, Context, Result};
use no_mistakes_core::codebase::postgres::normalize_schema_catalog_path;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::paths::is_portably_absolute_path;

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub(super) use no_mistakes_postgres_engine::lock_inventory::compare_baseline as compare;
use no_mistakes_postgres_rules::lock_inventory::validate;

#[derive(Debug)]
pub(super) struct InvalidBaseline;

impl std::fmt::Display for InvalidBaseline {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("invalid baseline contents")
    }
}

pub(super) fn relative_path(raw: &str) -> Result<PathBuf> {
    let invalid = || anyhow!("{RULE_ID} baselineFile must be a non-empty repository-relative path");
    if is_portably_absolute_path(Path::new(raw)) || raw.contains('\\') {
        return Err(invalid());
    }
    normalize_schema_catalog_path(raw).map_err(|_| invalid())
}

pub(super) fn read_baseline(
    root: &Path,
    file: &str,
    sources: &SourceStore,
) -> Result<Option<LockInventoryBaseline>> {
    let path = RepoPath::resolve_native_path(root, &relative_path(file)?);
    let canonical_root = root.canonicalize().context("resolve repository root")?;
    let context = || format!("read {RULE_ID} baseline {file}");
    let mut exists = true;
    for ancestor in path.ancestors().take_while(|path| *path != root) {
        match ancestor.canonicalize() {
            Ok(canonical) => {
                ensure!(
                    canonical.starts_with(&canonical_root),
                    "{} is outside the repository",
                    ancestor.display()
                );
                break;
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {
                if let Ok(metadata) = ancestor.symlink_metadata() {
                    ensure!(
                        !metadata.is_symlink(),
                        "{} is a broken symbolic link",
                        ancestor.display()
                    );
                }
                exists = false;
            }
            Err(error) => return Err(error).with_context(context),
        }
    }
    if !exists {
        return Ok(None);
    }
    ensure!(
        path.symlink_metadata().with_context(context)?.is_file(),
        "{RULE_ID} baseline {file} must be a regular file"
    );
    let source = sources.read_path(&path).with_context(context)?;
    let baseline = LockInventoryBaseline::from_json_lines(&source)
        .context(InvalidBaseline)
        .with_context(context)?;
    validate(&baseline)
        .context(InvalidBaseline)
        .with_context(context)?;
    Ok(Some(baseline))
}
