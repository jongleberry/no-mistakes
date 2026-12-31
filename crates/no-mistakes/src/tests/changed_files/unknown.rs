use crate::codebase::missing_paths::{unknown_paths, UNKNOWN_CHANGED_FILE};
use crate::tests::Warning;
use anyhow::Result;
use std::path::{Path, PathBuf};

const UNKNOWN_CHANGED_FILE_TYPE: &str = "unknown-changed-file";

impl Warning {
    pub(in crate::tests) fn unknown_changed_file(file: String) -> Self {
        Self::unknown_path(file, UNKNOWN_CHANGED_FILE)
    }

    fn unknown_path(file: String, message: &str) -> Self {
        Self {
            r#type: UNKNOWN_CHANGED_FILE_TYPE.into(),
            message: message.into(),
            file,
            line: None,
        }
    }

    /// Whether formats without a place for warnings print this one to stderr.
    pub fn belongs_on_stderr(&self) -> bool {
        matches!(
            self.r#type.as_str(),
            "dotnet-msbuild-fallback"
                | "cargo-doctest-path"
                | "source-parse-error"
                | crate::tests::plan_config::UNTRACED_DELETED_FILE_WARNING
                | "go-module-not-in-go-work"
                | "go-work-unreadable"
                | "junit-extension-autodetection"
                | "kotlin-task-unresolved"
                | "django-route-unresolved"
                | "django-settings-unresolved"
                | "fastapi-route-unresolved"
                | "python-fixture-unanalyzable"
                | "python-http-unresolved"
                | "python-django-runner"
                | "python-django-setup"
                | crate::tests::entrypoint_diagnostics::SYMBOL_WARNING
                | crate::tests::entrypoint_diagnostics::UNSUPPORTED_SYMBOL
                | "python-import-unresolved"
                | "ruby-mixin-unresolved"
                | "unconfigured-language"
                | "unconfigured-test-runner"
                | "unreadable-launch-folder"
                | "unknown-types-version"
                | "unplaced-rust-name"
                | "playwright-suffix-filter"
                | "vitest-substring-filter"
                | crate::tests::queue_globs::WARNING_TYPE
                | crate::tests::unread_markdown::WARNING_TYPE
        ) || (self.r#type == "unaccounted-change" && self.file.ends_with(".sql"))
            || self.is_unknown_changed_file()
    }

    #[doc(hidden)]
    pub fn is_unknown_changed_file(&self) -> bool {
        self.r#type == UNKNOWN_CHANGED_FILE_TYPE
    }
}

/// Warn about each file the caller named that is neither on disk nor known to
/// Git. `explained` holds the files that a diff reports.
pub(super) fn unknown_file_warnings(
    root: &Path,
    named: &[PathBuf],
    explained: &[&[PathBuf]],
    base: Option<&str>,
) -> Result<Vec<Warning>> {
    let is_explained = |file: &PathBuf| explained.iter().any(|files| files.contains(file));
    let candidates = named.iter().filter(|file| !is_explained(file)).cloned();
    let unknown = unknown_paths(root, candidates, base)?;
    let warnings = named.iter().filter(|file| unknown.contains(*file));
    Ok(warnings
        .map(|file| {
            Warning::unknown_path(
                crate::codebase::ts_source::relative_slash_path(root, file),
                "path missing from disk and Git inputs. Results may be incomplete. \
                 Check the spelling or, for a rename, pass the new path or the diff containing the rename.",
            )
        })
        .collect())
}
