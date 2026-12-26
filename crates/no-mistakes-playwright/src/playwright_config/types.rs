use crate::url::{comparable_origin, is_local_origin, split_origin};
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
    pub uncertain_config_line: Option<u32>,
    pub uncertain_config_name: Option<String>,
    pub pattern_options: crate::facts::test_patterns::PatternOptions,
    pub base_url: Option<String>,
    /// The `testIdAttribute` resolved from the Playwright config's `use` block,
    /// or `None` when it could not be read statically (e.g. the config is built
    /// by a helper function). `None` is the signal for callers to fall back to
    /// the configured `tests.playwright.selectors.testIds`.
    pub test_id_attribute: Option<String>,
    /// The `baseURL`/`testIdAttribute` readings that decided this project's
    /// effective setting but could not be read statically, sorted by config
    /// file, line and key. Empty when the setting is readable or genuinely absent.
    pub unreadable_browser_settings: Vec<UnreadableBrowserSetting>,
}

// A `baseURL`/`testIdAttribute` the config could not statically read, with
// the file and line of the unreadable expression.
#[derive(Clone, Eq, PartialEq, Ord, PartialOrd)]
pub struct UnreadableBrowserSetting {
    pub key: &'static str,
    pub file: PathBuf,
    pub line: u32,
    /// The absolute URLs that the unreadable expression spells out, plus the
    /// root value a project-level unreadable value hides and what a spread
    /// that can supply the setting writes.
    pub written_urls: Vec<String>,
}

impl UnreadableBrowserSetting {
    /// The path of `url` in the app, when this `baseURL` can be its origin: the
    /// config spells that origin out, or its host is local. Any other origin is
    /// another site.
    pub fn app_path(&self, url: &str) -> Option<String> {
        crate::url::navigation_paths(url, &self.written_urls)
            .into_iter()
            .next()
            .or_else(|| {
                let (origin, path) = split_origin(url)?;
                let origin = comparable_origin(origin);
                let written = |known: &String| {
                    split_origin(known).is_some_and(|(known, _)| comparable_origin(known) == origin)
                };
                (is_local_origin(&origin) || self.written_urls.iter().any(written))
                    .then(|| path.to_owned())
            })
    }
}

#[derive(Default)]
pub struct ParsedOptions {
    pub uncertain_config_line: Option<u32>,
    pub uncertain_config_name: Option<String>,
    pub directory_error: Option<String>,
    pub directory_accessor: Option<PathBuf>,
    pub name: Option<String>,
    pub test_dir: Option<String>,
    pub directory_unknown: bool,
    pub test_match: Option<crate::facts::test_patterns::Patterns>,
    pub test_ignore: Option<crate::facts::test_patterns::Patterns>,
    pub base_url: super::merge::BrowserSetting,
    pub test_id_attribute: super::merge::BrowserSetting,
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
            no_mistakes_rule_kernel::paths::resolve(root, &self.config_dir).join(path)
        }
    }
}

impl PlaywrightConfig {
    pub fn matcher_warnings(&self, root: &Path) -> Vec<String> {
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

pub struct RecoveredProjects {
    pub projects: Vec<TestProject>,
    pub unresolved: Option<(u32, crate::schema::UnresolvedPlaywrightCause)>,
}

pub trait GraphProjectResolver: Sync {
    fn resolve_projects(
        &self,
        program: &oxc_ast::ast::Program<'_>,
        object: &oxc_ast::ast::ObjectExpression<'_>,
        source: &str,
        path: &Path,
        config_dir: &Path,
        root: &mut ParsedOptions,
    ) -> anyhow::Result<RecoveredProjects>;
}

pub type ProjectFailures = Vec<(Option<String>, anyhow::Error)>;
