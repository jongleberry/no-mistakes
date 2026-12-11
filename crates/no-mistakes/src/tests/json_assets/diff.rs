// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
use super::keys::{self, ChangedKey};
use crate::tests::changed_files::{has_explicit_diff_source, ChangedFiles};
use crate::tests::config_invalidation::apply_unified_hunks;
use crate::tests::diff_parser::{DiffFile, DiffFileStatus};
use crate::tests::prepared_plan::revisions::RevisionSources;
use crate::tests::PlanArgs;
use anyhow::{bail, ensure, Context, Result};
use no_mistakes::codebase::ts_source::SourceStore;
use no_mistakes::config::v2::schema::TestPlanJsonAsset;
use std::path::Path;

pub(super) fn asset_keys(
    args: &PlanArgs,
    collected: &ChangedFiles,
    sources: &SourceStore,
    revisions: &RevisionSources,
    path: &Path,
    policy: &TestPlanJsonAsset,
) -> Result<Vec<ChangedKey>> {
    let mut patches = collected
        .diff_files
        .iter()
        .filter(|diff| diff.path == path || diff.old_path.as_deref() == Some(path));
    let patch = patches.next().context("no unified diff for the asset")?;
    ensure!(
        patches.next().is_none(),
        "multiple unified diff entries for the asset"
    );
    ensure!(
        patch.status == DiffFileStatus::Modified,
        "asset path was added, removed, renamed, or copied"
    );
    let explicit = has_explicit_diff_source(args);
    let from_git = collected.git_files.iter().any(|file| file == path);
    ensure!(
        !(explicit && from_git),
        "asset occurs in both Git and explicit diff inputs"
    );

    let manually_listed = collected.manual_files.iter().any(|file| file == path);
    let record_key = policy.record_key.as_deref().unwrap_or("id");
    if from_git {
        let after = revisions
            .read_git_diff_head(path)
            .context("cannot read the Git diff endpoint")?;
        if manually_listed {
            let checkout = sources
                .read_path(path)
                .context("cannot read the manually listed asset")?;
            ensure!(
                checkout.replace("\r\n", "\n") == after.replace("\r\n", "\n"),
                "manually listed asset differs from the Git diff endpoint"
            );
        }
        let after = after.replace("\r\n", "\n");
        let before = apply_unified_hunks(&after, patch, true)?;
        return keys::changed_keys(&before, &after, record_key);
    }
    ensure!(
        !manually_listed,
        "manually listed asset may include edits outside the explicit diff"
    );
    let checkout = sources
        .read_path(path)
        .context("cannot read the checkout asset")?;
    let checkout = checkout.replace("\r\n", "\n");
    explicit_keys(&checkout, patch, record_key)
}

fn explicit_keys(checkout: &str, patch: &DiffFile, record_key: &str) -> Result<Vec<ChangedKey>> {
    // An empty hunk range can apply to both sides of a patch. Require
    // an unambiguous checkout side before using its keys to skip tests.
    match (
        apply_unified_hunks(checkout, patch, true),
        apply_unified_hunks(checkout, patch, false),
    ) {
        (Ok(before), Ok(after)) if before == checkout && after == checkout => {
            keys::changed_keys(&before, &after, record_key)
        }
        (Ok(_), Ok(_)) => {
            bail!("unified diff applies in both directions with ambiguous changed keys")
        }
        (Ok(before), Err(_)) => keys::changed_keys(&before, checkout, record_key),
        (Err(_), Ok(after)) => keys::changed_keys(checkout, &after, record_key),
        (Err(reverse), Err(forward)) => bail!(
            "unified diff applies to neither checkout side (reverse: {reverse}; forward: {forward})"
        ),
    }
}
