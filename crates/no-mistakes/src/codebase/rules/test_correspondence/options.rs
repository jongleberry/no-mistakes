use anyhow::{ensure, Result};
use serde::Deserialize;

#[derive(Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Language {
    #[default]
    #[serde(rename = "typescript", alias = "javascript")]
    TypeScript,
    Rust,
    Python,
    Go,
    Ruby,
    Php,
    Java,
    Kotlin,
    Elixir,
    Dart,
    Swift,
    Csharp,
}

#[derive(Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Direction {
    #[default]
    Both,
    TestToSource,
    SourceToTest,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Check {
    Location,
    Subject,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Options {
    pub(super) language: Language,
    pub(super) test_name_patterns: Option<Vec<String>>,
    pub(super) test_directories: Option<Vec<String>>,
    pub(super) source_directories: Option<Vec<String>>,
    pub(super) stem_suffixes_to_strip: Option<Vec<String>>,
    pub(super) integration_directories: Option<Vec<String>>,
    pub(super) inline_test_modules: Option<Vec<String>>,
    #[serde(default)]
    pub(super) direction: Direction,
    pub(super) checks: Option<Vec<Check>>,
    pub(super) baseline_file: Option<String>,
}

impl Options {
    pub(super) fn checks(&self, check: Check) -> bool {
        self.checks.as_ref().is_none_or(|checks| checks.contains(&check))
    }

    pub(super) fn validate(&self) -> Result<()> {
        if let Some(patterns) = &self.test_name_patterns {
            for pattern in patterns {
                ensure!(
                    pattern.bytes().filter(|&byte| byte == b'*').count() == 1
                        && pattern.len() > 1
                        && !pattern.contains(['/', '\\', '?', '[', ']']),
                    "testNamePatterns entries must be file-name patterns with one '*' stem: {pattern}"
                );
            }
        }
        for directories in [&self.test_directories, &self.integration_directories, &self.source_directories]
            .into_iter()
            .flatten()
        {
            for directory in directories {
                ensure!(
                    !directory.is_empty()
                        && directory.split('/').all(|part| !matches!(part, "" | "." | ".."))
                        && !directory.contains('\\'),
                    "test directories must be nonempty relative paths: {directory}"
                );
            }
        }
        if let Some(path) = &self.baseline_file {
            ensure!(
                !path.is_empty()
                    && !path.contains(['\\', ':'])
                    && path.split('/').all(|part| !matches!(part, "" | "." | "..")),
                "baselineFile must be a nonempty path relative to the analysis root"
            );
        }
        Ok(())
    }
}
