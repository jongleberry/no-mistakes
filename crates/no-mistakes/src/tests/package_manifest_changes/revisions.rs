// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/

use super::super::prepared_plan::revisions::{RevisionRead, RevisionSources};
use std::path::Path;
use std::sync::Arc;

pub(super) fn read_manifest_before(
    revisions: &RevisionSources,
    manifest: &Path,
    file: &str,
) -> Result<(Arc<str>, bool), String> {
    let Some(base) = revisions.base_name() else {
        return Err(format!(
            "Could not determine old content of `{file}`. Provide `--base` to enable targeted package dependency analysis; full-suite selection requires global fallback opt-in."
        ));
    };
    match revisions.read_base_state(manifest) {
        RevisionRead::Present(before) => Ok((before, false)),
        RevisionRead::Absent => Ok((Arc::from("{}"), true)),
        RevisionRead::MissingRef => Err(format!(
            "Could not read `{file}` at base ref `{base}`; full-suite selection requires global fallback opt-in"
        )),
        RevisionRead::Failed => Err(format!(
            "Could not read `{file}` at base ref `{base}`: failed to decode UTF-8 content; full-suite selection requires global fallback opt-in"
        )),
    }
}

pub(super) fn read_manifest_after(
    revisions: &RevisionSources,
    manifest: &Path,
    file: &str,
) -> Result<(Arc<str>, bool), String> {
    if revisions.head_name().is_none() && revisions.is_diff_only() {
        return Err(format!(
            "Could not determine new content in diff-only mode. Provide `--head` to enable targeted package dependency analysis for `{file}`; full-suite selection requires global fallback opt-in"
        ));
    }
    match revisions.read_after_state(manifest) {
        RevisionRead::Present(after) => Ok((after, false)),
        RevisionRead::Absent => Ok((Arc::from("{}"), true)),
        RevisionRead::MissingRef => {
            let head = revisions.head_name().unwrap_or("");
            Err(format!(
                "Could not read `{file}` at head ref `{head}`; full-suite selection requires global fallback opt-in"
            ))
        }
        RevisionRead::Failed => Err(format!(
            "Could not read `{file}`: failed to read or decode UTF-8 content; full-suite selection requires global fallback opt-in"
        )),
    }
}
