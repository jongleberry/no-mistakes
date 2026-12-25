//! Plan warnings for queue globs that select no file.

use super::Warning;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use crate::queue::globs::{unmatched_globs, UNMATCHED_GLOB_EFFECT};
use std::path::{Path, PathBuf};

pub(super) const WARNING_TYPE: &str = "empty-queue-glob";

/// The queue edges of the plan's graph follow these globs, so a glob without a
/// file can cost the plan a test.
pub(super) fn warnings(
    root: &Path,
    config: &NoMistakesConfig,
    sources: &SourceStore,
    visible: &[PathBuf],
) -> Vec<Warning> {
    unmatched_globs(root, config, sources, visible)
        .into_iter()
        .map(|glob| Warning {
            r#type: WARNING_TYPE.into(),
            file: relative_slash_path(root, &glob.file),
            line: u32::try_from(glob.line).ok(),
            message: format!("{}. {UNMATCHED_GLOB_EFFECT}", glob.message),
        })
        .collect()
}

/// Whether `--format commands` and `paths`, which have no warning field, print
/// this warning on stderr.
pub(crate) fn printed_on_stderr(warning: &Warning) -> bool {
    matches!(
        warning.r#type.as_str(),
        "dotnet-msbuild-fallback" | "unreadable-launch-folder" | WARNING_TYPE
    )
}
