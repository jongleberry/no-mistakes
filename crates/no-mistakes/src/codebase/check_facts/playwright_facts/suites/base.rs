pub(crate) struct Base {
    pub path: Vec<u32>,
    pub url: Option<url::Url>,
    pub retain_project: bool,
    pub uncertain: bool,
}

impl Base {
    pub(super) fn new(
        usage: &no_mistakes_playwright::playwright_urls::SuiteUse,
        url: Option<url::Url>,
        retain_project: bool,
    ) -> Self {
        Self {
            path: usage.suite_path.clone(),
            url,
            retain_project,
            uncertain: false,
        }
    }
}
