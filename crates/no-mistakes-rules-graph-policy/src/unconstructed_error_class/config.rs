use serde::Deserialize;

#[derive(Debug, Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Options {
    /// Repository-relative globs for files that only exercise code, such as a
    /// shared `test-helpers/` directory. They extend the built-in `__tests__`
    /// and `.test.`/`.spec.` classification.
    pub(super) test_files: Vec<String>,
}

impl Options {
    pub(crate) fn test_file_matcher(
        &self,
    ) -> anyhow::Result<no_mistakes_core::codebase::rules::path_filter::GlobMatcher> {
        no_mistakes_core::codebase::rules::path_filter::GlobMatcher::new(
            &self.test_files,
            "unconstructed-error-class options.testFiles",
        )
    }
}
