use anyhow::{ensure, Result};
use serde::Deserialize;

pub use no_mistakes_testing_engine::ids::TEST_CORRESPONDENCE as RULE_ID;

#[derive(Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Language {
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
pub enum Direction {
    #[default]
    Both,
    TestToSource,
    SourceToTest,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Check {
    Location,
    Subject,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    pub language: Language,
    pub test_name_patterns: Option<Vec<String>>,
    pub test_directories: Option<Vec<String>>,
    pub source_directories: Option<Vec<String>>,
    pub stem_suffixes_to_strip: Option<Vec<String>>,
    pub integration_directories: Option<Vec<String>>,
    pub inline_test_modules: Option<Vec<String>>,
    #[serde(default)]
    pub direction: Direction,
    pub checks: Option<Vec<Check>>,
    pub baseline_file: Option<String>,
}

impl Options {
    pub fn checks(&self, check: Check) -> bool {
        self.checks
            .as_ref()
            .is_none_or(|checks| checks.contains(&check))
    }

    pub fn validate(&self) -> Result<()> {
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
        for directories in [
            &self.test_directories,
            &self.integration_directories,
            &self.source_directories,
        ]
        .into_iter()
        .flatten()
        {
            for directory in directories {
                ensure!(
                    !directory.is_empty()
                        && directory
                            .split('/')
                            .all(|part| !matches!(part, "" | "." | ".."))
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
