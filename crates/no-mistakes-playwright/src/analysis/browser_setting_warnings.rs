use super::context::RouteIndex;
use crate::facts::paths::relative_string;
use crate::facts::DiscoveredTestFile;
use crate::playwright_config::UnreadableBrowserSetting;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[cfg(test)]
mod tests;

/// A `baseURL` or `testIdAttribute` that could not be read, with a use that lost
/// a match because of it.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct BrowserSettingWarning {
    pub key: &'static str,
    pub config_file: PathBuf,
    pub config_line: u32,
    pub test_file: Arc<String>,
    /// The page object, fixture or helper that holds the use. `None` is the spec.
    pub usage_file: Option<Arc<String>>,
    pub usage_line: u32,
    /// The URL or the `getByTestId` call.
    pub usage: String,
    /// Every other spec that lost a match to the same config line.
    pub other_specs: Vec<Arc<String>>,
}

impl BrowserSettingWarning {
    pub fn message(&self, root: &Path) -> String {
        self.describe(&format!(
            " in `{}` at line {}",
            relative_string(root, &self.config_file),
            self.config_line,
        ))
    }

    /// Plans carry the config location separately. The spec use still needs its own location.
    pub fn plan_message(&self) -> String {
        self.describe("")
    }

    fn describe(&self, location: &str) -> String {
        let place = match &self.usage_file {
            Some(file) => format!("in `{file}` at line {}", self.usage_line),
            None => format!("at line {}", self.usage_line),
        };
        let (lost, fix) = match self.key {
            "baseURL" => (
                format!(
                    "uses `{}` {place}, whose path is a known route, but the URL matches nothing without `baseURL`",
                    self.usage
                ),
                "open the path without the origin",
            ),
            _ => (
                format!(
                    "calls `{}` {place}, which matches no selector in the app",
                    self.usage
                ),
                "set `tests.playwright.testIdAttribute` in the no-mistakes config",
            ),
        };
        let others = if self.other_specs.is_empty() {
            String::new()
        } else if location.is_empty() && self.other_specs.len() > 3 {
            format!(" Also affected: {} more specs. See the Playwright coverage report for their names.", self.other_specs.len())
        } else {
            let names = self.other_specs.iter().map(|spec| format!("`{spec}`"));
            format!(" Also affected: {}.", names.collect::<Vec<_>>().join(", "))
        };
        format!(
            "`{}`{location} cannot be read statically. Spec `{}` {lost}.{others} Coverage and test plans can miss these tests. Use a literal value, or {fix}.",
            self.key, self.test_file,
        )
    }
}

/// A use of an unread setting in the analysis of one app. Another app can match
/// a call that is lost here.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BrowserSettingUse {
    pub warning: BrowserSettingWarning,
    pub lost: bool,
}

/// Keep one warning for each unread config line, however many specs it affects.
/// A use that any app matched is not lost.
pub fn one_per_config_line(uses: Vec<BrowserSettingUse>) -> Vec<BrowserSettingWarning> {
    let (lost, matched): (Vec<_>, Vec<_>) = uses.into_iter().partition(|setting| setting.lost);
    let matched: BTreeSet<_> = matched.into_iter().map(|setting| setting.warning).collect();
    let mut warnings: Vec<_> = lost
        .into_iter()
        .map(|setting| setting.warning)
        .filter(|warning| !matched.contains(warning))
        .collect();
    warnings.sort();
    warnings
        .chunk_by(|a, b| {
            (a.key, &a.config_file, a.config_line) == (b.key, &b.config_file, b.config_line)
        })
        .map(|group| {
            let mut specs = group.chunk_by(|a, b| a.test_file == b.test_file);
            // Imported visits add the caller as coverage evidence. For a
            // duplicate URL, point the diagnostic at the actual navigation.
            let first = &group[0];
            let usage = specs
                .next()
                .unwrap_or_default()
                .iter()
                .find(|item| item.usage_file.is_some() && item.usage == first.usage)
                .unwrap_or(first);
            BrowserSettingWarning {
                other_specs: specs.map(|uses| uses[0].test_file.clone()).collect(),
                ..usage.clone()
            }
        })
        .collect()
}

/// Collects the uses of one unread setting in one spec.
pub(super) struct SettingUses<'a> {
    readings: Vec<UnreadableBrowserSetting>,
    test_file: &'a Arc<String>,
    uses: Vec<BrowserSettingUse>,
}

impl<'a> SettingUses<'a> {
    pub(super) fn new(
        test_file: &DiscoveredTestFile,
        rel_test_file: &'a Arc<String>,
        key: &str,
    ) -> Self {
        Self {
            readings: test_file.unreadable_browser_settings(key),
            test_file: rel_test_file,
            uses: Vec::new(),
        }
    }

    /// Record an absolute URL that no known `baseURL` answers, when it can open a
    /// route of the app.
    pub(super) fn record_url(
        &mut self,
        routes: &RouteIndex,
        file: Option<&Arc<String>>,
        line: u32,
        url: &str,
    ) {
        for index in 0..self.readings.len() {
            let path = self.readings[index].app_path(url);
            if path.is_some_and(|path| {
                routes
                    .diagnostic_path(&path)
                    .is_some_and(|local| routes.can_open(local))
            }) {
                self.push(index, file, line, url, true);
            }
        }
    }

    pub(super) fn record_selector(&mut self, line: u32, call: &str, matched: bool) {
        if call.starts_with("getByTestId(") {
            for index in 0..self.readings.len() {
                self.push(index, None, line, call, !matched);
            }
        }
    }

    fn push(
        &mut self,
        index: usize,
        file: Option<&Arc<String>>,
        line: u32,
        usage: &str,
        lost: bool,
    ) {
        let reading = &self.readings[index];
        let warning = BrowserSettingWarning {
            key: reading.key,
            config_file: reading.file.clone(),
            config_line: reading.line,
            test_file: Arc::clone(self.test_file),
            usage_file: file.cloned(),
            usage_line: line,
            usage: usage.to_owned(),
            other_specs: Vec::new(),
        };
        self.uses.push(BrowserSettingUse { warning, lost });
    }

    pub(super) fn into_uses(self) -> Vec<BrowserSettingUse> {
        self.uses
    }
}
