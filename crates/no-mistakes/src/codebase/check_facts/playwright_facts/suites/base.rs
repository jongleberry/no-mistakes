pub(crate) struct Base {
    pub path: Vec<u32>,
    pub url: Option<url::Url>,
    pub registration: bool,
    pub uncertain: bool,
    pub retain_project: bool,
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
            registration: usage.registration,
            uncertain: false,
            retain_project: retain_project && !usage.static_options && !usage.registration,
        }
    }
}
