use crate::facts::paths::relative_string;
use crate::facts::DiscoveredTestFile;
use crate::playwright_config::UnreadableBrowserSetting;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[cfg(test)]
mod tests;

/// A `baseURL` or `testIdAttribute` that could not be read, with the first use
/// in a spec that lost a match because of it.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct BrowserSettingWarning {
    pub key: &'static str,
    pub config_file: PathBuf,
    pub config_line: u32,
    pub test_file: Arc<String>,
    pub test_line: u32,
    /// The URL or the `getByTestId` call.
    pub usage: String,
    /// How many more specs lost a match to the same config line.
    pub other_specs: usize,
}

impl BrowserSettingWarning {
    pub fn message(&self, root: &Path) -> String {
        let (lost, fix) = match self.key {
            "baseURL" => (
                format!(
                    "uses `{}` at line {}, whose path is a known route, but the URL matches nothing without `baseURL`",
                    self.usage, self.test_line
                ),
                "open the path without the origin",
            ),
            _ => (
                format!(
                    "calls `{}` at line {}, which matches no selector in the app",
                    self.usage, self.test_line
                ),
                "set `tests.playwright.testIdAttribute` in the no-mistakes config",
            ),
        };
        let others = match self.other_specs {
            0 => String::new(),
            1 => " 1 more spec is affected.".to_string(),
            count => format!(" {count} more specs are affected."),
        };
        format!(
            "`{}` in `{}` at line {} cannot be read statically. Spec `{}` {lost}.{others} Coverage and test plans can miss these tests. Use a literal value, or {fix}.",
            self.key,
            relative_string(root, &self.config_file),
            self.config_line,
            self.test_file,
        )
    }
}

/// Keep one warning for each unread config line, however many specs it affects.
pub fn one_per_config_line(mut warnings: Vec<BrowserSettingWarning>) -> Vec<BrowserSettingWarning> {
    warnings.sort();
    warnings
        .chunk_by(|a, b| {
            (a.key, &a.config_file, a.config_line) == (b.key, &b.config_file, b.config_line)
        })
        .map(|group| {
            let specs = group.chunk_by(|a, b| a.test_file == b.test_file).count();
            BrowserSettingWarning {
                other_specs: specs - 1,
                ..group[0].clone()
            }
        })
        .collect()
}

/// The first use in one spec that lost a match to an unread setting.
pub(super) struct LostUse<'a> {
    readings: Vec<UnreadableBrowserSetting>,
    first: Option<(u32, &'a str)>,
}

impl<'a> LostUse<'a> {
    pub(super) fn new(test_file: &DiscoveredTestFile, key: &str) -> Self {
        Self {
            readings: test_file.unreadable_browser_settings(key),
            first: None,
        }
    }

    pub(super) fn record(&mut self, line: u32, usage: &'a str, lost: impl FnOnce() -> bool) {
        if self.first.is_none() && !self.readings.is_empty() && lost() {
            self.first = Some((line, usage));
        }
    }

    pub(super) fn into_warnings(
        self,
        test_file: &Arc<String>,
    ) -> impl Iterator<Item = BrowserSettingWarning> + use<'_, 'a> {
        let first = self.first;
        self.readings.into_iter().filter_map(move |reading| {
            let (test_line, usage) = first?;
            Some(BrowserSettingWarning {
                key: reading.key,
                config_file: reading.file,
                config_line: reading.line,
                test_file: test_file.clone(),
                test_line,
                usage: usage.to_owned(),
                other_specs: 0,
            })
        })
    }
}
