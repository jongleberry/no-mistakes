use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct PlaywrightConfig {
    pub name: Option<String>,
    pub projects: Vec<TestProject>,
}

#[derive(Clone)]
pub struct TestProject {
    pub name: Option<String>,
    pub config_dir: PathBuf,
    pub test_dir: String,
    pub test_match: Vec<String>,
    pub test_ignore: Vec<String>,
    // A wrapped config with an uncertain name cannot use child-name fallback.
    pub(crate) uncertain_config_line: Option<u32>,
    pub(crate) uncertain_config_name: Option<String>,
    pub(crate) pattern_options: crate::playwright::test_patterns::PatternOptions,
    pub base_url: Option<String>,
    /// The `testIdAttribute` resolved from the Playwright config's `use` block,
    /// or `None` when it could not be read statically (e.g. the config is built
    /// by a helper function). `None` is the signal for callers to fall back to
    /// the configured `tests.playwright.selectors.testIds`.
    pub test_id_attribute: Option<String>,
}

#[derive(Default)]
pub(super) struct ParsedOptions {
    pub(super) uncertain_config_line: Option<u32>,
    pub(super) uncertain_config_name: Option<String>,
    pub(super) directory_error: Option<String>,
    pub(super) directory_accessor: Option<PathBuf>,
    pub(super) name: Option<String>,
    pub(super) test_dir: Option<String>,
    pub(super) directory_unknown: bool,
    pub(super) test_match: Option<crate::playwright::test_patterns::Patterns>,
    pub(super) test_ignore: Option<crate::playwright::test_patterns::Patterns>,
    pub(super) base_url: crate::integration_tests::BrowserSetting,
    pub(super) test_id_attribute: crate::integration_tests::BrowserSetting,
}

impl PlaywrightConfig {
    pub fn test_id_attributes(&self) -> Vec<String> {
        let mut attributes: Vec<String> = self
            .projects
            .iter()
            .filter_map(|project| project.test_id_attribute.clone())
            .collect();
        attributes.sort();
        attributes.dedup();
        attributes
    }
}

impl TestProject {
    pub fn test_dir(&self, root: &Path) -> PathBuf {
        let path = Path::new(&self.test_dir);
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            crate::config::resolve(root, &self.config_dir).join(path)
        }
    }
}

impl PlaywrightConfig {
    pub(crate) fn matcher_warnings(&self, root: &Path) -> Vec<String> {
        let mut warnings = self
            .projects
            .iter()
            .flat_map(|project| {
                project
                    .pattern_options
                    .test_match
                    .warnings
                    .iter()
                    .chain(project.pattern_options.test_ignore.warnings.iter())
            })
            .map(|warning| warning.render(root))
            .collect::<Vec<_>>();
        warnings.sort();
        warnings.dedup();
        warnings
    }
}

impl ParsedOptions {
    pub(super) fn needs_directory_recovery(
        &self,
        graph: bool,
        unknown: impl FnOnce() -> bool,
    ) -> bool {
        // Runner resolution understands constants. A getter, however, is a
        // definite override even when the root directory cannot be read.
        (graph && self.directory_error.is_some()) || (self.inherits_directory() && unknown())
    }

    fn inherits_directory(&self) -> bool {
        self.test_dir.is_none()
            && self.directory_accessor.is_none()
            && self.directory_error.is_none()
    }

    pub(super) fn validate_directory(&self, root: &Self) -> anyhow::Result<()> {
        let source = if self.inherits_directory() {
            root
        } else {
            self
        };
        if let Some(error) = &source.directory_error {
            let project = source
                .name
                .as_ref()
                .map(|name| format!(" (project {name})"))
                .unwrap_or_default();
            anyhow::bail!("{error}{project}");
        }
        super::validate_directory_accessor(
            source.directory_accessor.as_deref(),
            source.name.as_deref(),
        )
    }
}
