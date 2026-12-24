use std::path::PathBuf;

#[derive(Clone, Eq, PartialEq, Ord, PartialOrd)]
pub struct TestProjectContext {
    pub uncertain: bool,
    pub base_url: Option<String>,
    /// The attribute(s) that `getByTestId(...)` resolves to for this project's
    /// tests. Usually one, but the `selectors.testIds` fallback (used when the
    /// Playwright config's `testIdAttribute` is not statically readable) can
    /// contribute several.
    pub test_id_attributes: Vec<String>,
    /// The `baseURL`/`testIdAttribute` readings deciding this project's
    /// effective settings that the Playwright config could not statically
    /// read. Empty when the settings are readable or genuinely absent.
    pub unreadable_browser_settings: Vec<crate::playwright_config::UnreadableBrowserSetting>,
}

#[derive(Clone)]
pub struct DiscoveredTestFile {
    pub path: PathBuf,
    pub contexts: Vec<TestProjectContext>,
}

impl DiscoveredTestFile {
    pub fn base_urls(&self) -> Vec<String> {
        let mut urls: Vec<String> = self
            .contexts
            .iter()
            .filter_map(|context| context.base_url.clone())
            .collect();
        urls.sort();
        urls.dedup();
        urls
    }

    pub fn test_id_attributes(&self) -> Vec<String> {
        let mut attributes: Vec<String> = self
            .contexts
            .iter()
            .flat_map(|context| context.test_id_attributes.iter().cloned())
            .collect();
        attributes.sort();
        attributes.dedup();
        attributes
    }

    /// The path of `url` in the app, when an unread `baseURL` can be its origin.
    pub fn unread_origin_path(&self, url: &str) -> Option<String> {
        self.unreadable_browser_settings("baseURL")
            .iter()
            .find_map(|reading| reading.app_path(url))
    }

    // The unreadable readings of one key across the file's project contexts,
    // deduplicated by config file and line.
    pub fn unreadable_browser_settings(
        &self,
        key: &str,
    ) -> Vec<crate::playwright_config::UnreadableBrowserSetting> {
        let mut readings: Vec<_> = self
            .contexts
            .iter()
            .flat_map(|context| context.unreadable_browser_settings.iter().cloned())
            .filter(|reading| reading.key == key)
            .collect();
        readings.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
        readings.dedup_by(|a, b| a.file == b.file && a.line == b.line);
        readings
    }
}
