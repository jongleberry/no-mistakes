use super::{test_runner, PreparedTestPlanRequest, TestFramework};
use anyhow::Result;
use no_mistakes_core::codebase::test_discovery::{DiscoveredTests, TestRunner};
use no_mistakes_core::config::v2::schema::{NoMistakesConfig, StringOrList};
use std::borrow::Cow;

impl PreparedTestPlanRequest {
    /// Reuse discovery's module boundaries when planning Go fallback.
    #[doc(hidden)]
    pub fn go_module_boundaries(
        &self,
    ) -> Option<&no_mistakes_core::codebase::lang_frontends::GoModuleBoundaries> {
        self.prepared_test_projects.go_module_boundaries()
    }

    /// Discover a runner outside the request's original preparation demand.
    /// The warning path uses this lazily so ordinary plans do not parse every
    /// runner configuration; it still reuses this request's file inventory,
    /// sources, workspace map, and TypeScript resolution.
    #[doc(hidden)]
    pub fn discover_tests_including_unprepared(
        &self,
        framework: TestFramework,
    ) -> Result<DiscoveredTests> {
        let runner = test_runner(framework);
        if self.prepared_test_projects.is_prepared(runner) {
            return self.discover_tests(framework);
        }
        let config = self.runner_discovery_config(framework)?;
        let visible_paths = self.root_visible_paths();
        match runner {
            TestRunner::Cargo => {
                no_mistakes_core::codebase::test_discovery::discover_cargo_tests_with_sources(
                    &self.root,
                    &config,
                    visible_paths,
                    &self.sources,
                )
            }
            TestRunner::Dotnet => {
                no_mistakes_core::codebase::test_discovery::discover_dotnet_tests_with_sources(
                    &self.root,
                    &config,
                    visible_paths,
                    &self.tsconfig,
                    &self.sources,
                )
            }
            _ => {
                no_mistakes_core::codebase::test_discovery::discover_tests_from_visible_with_sources(
                    &self.root,
                    &config,
                    runner,
                    visible_paths,
                    &self.tsconfig,
                    Some(&self.sources),
                )
            }
        }
    }

    fn runner_discovery_config(
        &self,
        framework: TestFramework,
    ) -> Result<Cow<'_, NoMistakesConfig>> {
        match framework {
            TestFramework::Vitest => {
                let vitest = &self.config.tests.vitest;
                if vitest.configs.is_some() || !vitest.projects.is_empty() {
                    return Ok(Cow::Borrowed(&self.config));
                }
                let mut paths =
                    no_mistakes_core::integration_tests::project_config::workspace_vitest_configs(
                        &self.root,
                        &self.workspace_map,
                        self.sources.inventory(),
                    );
                if paths.is_empty() {
                    let visible = self
                        .root_visible_paths()
                        .iter()
                        .map(|path| no_mistakes_core::codebase::ts_resolver::normalize_path(path))
                        .collect();
                    if let Some(raw) =
                        no_mistakes_core::integration_tests::project_config::vitest_root_config(
                            &self.root, &visible,
                        )
                    {
                        if is_vite_config(&raw) && self.vite_config_has_test_block(&raw)? {
                            paths.push(raw);
                        }
                    }
                } else {
                    let mut proven = Vec::with_capacity(paths.len());
                    for path in paths {
                        if !is_vite_config(&path) || self.vite_config_has_test_block(&path)? {
                            proven.push(path);
                        }
                    }
                    paths = proven;
                }
                if paths.is_empty() {
                    return Ok(Cow::Borrowed(&self.config));
                }
                let mut config = self.config.clone();
                for path in &paths {
                    if let Some((directory, _)) = path.rsplit_once('/') {
                        config
                            .tests
                            .vitest
                            .working_directories
                            .entry(path.clone())
                            .or_insert_with(|| directory.to_owned());
                    }
                }
                config.tests.vitest.configs = Some(StringOrList::Many(paths));
                Ok(Cow::Owned(config))
            }
            TestFramework::Playwright => {
                let playwright = &self.config.tests.playwright;
                if playwright.configs.is_some() || !playwright.projects.is_empty() {
                    return Ok(Cow::Borrowed(&self.config));
                }
                let paths =
                    no_mistakes_core::integration_tests::project_config::workspace_playwright_configs(
                        &self.root,
                        &self.workspace_map,
                        self.sources.inventory(),
                    );
                if paths.is_empty() {
                    return Ok(Cow::Borrowed(&self.config));
                }
                let mut config = self.config.clone();
                config.tests.playwright.configs = Some(StringOrList::Many(paths));
                Ok(Cow::Owned(config))
            }
            _ => Ok(Cow::Borrowed(&self.config)),
        }
    }

    fn vite_config_has_test_block(&self, raw_path: &str) -> Result<bool> {
        let path = no_mistakes_core::integration_tests::project_config::resolve_config_path(
            &self.root, raw_path,
        );
        let source = self
            .sources
            .read_path(&path)
            .map_err(|error| anyhow::anyhow!("read {}: {error}", path.display()))?;
        no_mistakes_core::integration_tests::project_config::vite_config_has_test_block(
            &path, &source,
        )
    }
}

fn is_vite_config(path: &str) -> bool {
    path.rsplit('/')
        .next()
        .is_some_and(|name| name.starts_with("vite.config."))
}
