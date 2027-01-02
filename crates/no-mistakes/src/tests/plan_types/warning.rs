use super::Warning;
use crate::codebase::missing_paths::UNKNOWN_CHANGED_FILE;

const UNKNOWN_CHANGED_FILE_TYPE: &str = "unknown-changed-file";

impl Warning {
    #[doc(hidden)]
    pub fn unknown_changed_file(file: String) -> Self {
        Self::unknown_path(file, UNKNOWN_CHANGED_FILE)
    }

    #[doc(hidden)]
    pub fn unknown_path(file: String, message: &str) -> Self {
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
                | "cargo-bench-skipped"
                | "cargo-doctest-path"
                | "source-parse-error"
                | "angular-config-unreadable"
                | "angular-build-unresolved"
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
                | "unresolved-entrypoint-symbol"
                | "unsupported-entrypoint-symbol"
                | "python-import-unresolved"
                | "ruby-mixin-unresolved"
                | "unconfigured-language"
                | "unconfigured-swift-test"
                | "unconfigured-test-runner"
                | "unreadable-launch-folder"
                | "unknown-types-version"
                | "unplaced-rust-name"
                | "playwright-project-missing"
                | "playwright-suffix-filter"
                | "vitest-substring-filter"
                | "empty-queue-glob"
                | "unreadable-markdown"
        ) || (self.r#type == "unaccounted-change" && self.file.ends_with(".sql"))
            || self.is_unknown_changed_file()
    }

    #[doc(hidden)]
    pub fn is_unknown_changed_file(&self) -> bool {
        self.r#type == UNKNOWN_CHANGED_FILE_TYPE
    }
}
