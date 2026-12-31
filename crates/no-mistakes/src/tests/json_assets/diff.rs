use crate::tests::changed_files::{has_explicit_diff_source, ChangedFiles};
use crate::tests::config_invalidation::apply_unified_hunks;
use crate::tests::diff_parser::{DiffFile, DiffFileStatus};
use crate::tests::prepared_plan::revisions::RevisionSources;
use crate::tests::PlanArgs;
use anyhow::{bail, ensure, Context, Result};
use no_mistakes::codebase::ts_source::SourceStore;
use std::path::Path;

pub(in crate::tests) fn endpoints(
    args: &PlanArgs,
    collected: &ChangedFiles,
    sources: &SourceStore,
    revisions: &RevisionSources,
    path: &Path,
) -> Result<(String, String)> {
    let mut patches = collected
        .diff_files
        .iter()
        .filter(|diff| diff.path == path || diff.old_path.as_deref() == Some(path));
    let asset_diff = patches.next().context("no unified diff for the asset")?;
    ensure!(
        patches.next().is_none(),
        "multiple unified diff entries for the asset"
    );
    ensure!(
        asset_diff.status == DiffFileStatus::Modified,
        "asset path was added, removed, renamed, or copied"
    );
    let explicit = has_explicit_diff_source(args);
    let from_git = collected.git_files.iter().any(|file| file == path);
    ensure!(
        !(explicit && from_git),
        "asset occurs in both Git and explicit diff inputs"
    );

    let manually_listed = collected.manual_files.iter().any(|file| file == path);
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
        let before = apply_unified_hunks(&after, asset_diff, true)?;
        return Ok((before, after));
    }
    ensure!(
        !manually_listed,
        "manually listed asset may include edits outside the explicit diff"
    );
    let checkout = sources
        .read_path(path)
        .context("cannot read the checkout asset")?;
    let checkout = checkout.replace("\r\n", "\n");
    explicit_endpoints(checkout, asset_diff)
}

fn explicit_endpoints(checkout: String, patch: &DiffFile) -> Result<(String, String)> {
    // An empty hunk range can apply to both sides of a patch. Require
    // an unambiguous checkout side before using its keys to skip tests.
    match (
        apply_unified_hunks(&checkout, patch, true),
        apply_unified_hunks(&checkout, patch, false),
    ) {
        (Ok(before), Ok(after)) if before == checkout && after == checkout => Ok((before, after)),
        (Ok(_), Ok(_)) => {
            bail!("unified diff applies in both directions with ambiguous changed keys")
        }
        (Ok(before), Err(_)) => Ok((before, checkout)),
        (Err(_), Ok(after)) => Ok((checkout, after)),
        (Err(reverse), Err(forward)) => bail!(
            "unified diff applies to neither checkout side (reverse: {reverse}; forward: {forward})"
        ),
    }
}
