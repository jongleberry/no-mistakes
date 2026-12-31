use super::{test_framework, test_runner, PreparedTestPlanRequest, TestFramework};
use no_mistakes_core::tests::{config_invalidation, plan};
use anyhow::Result;
use no_mistakes_core::codebase::test_discovery::{configure_python_tests, DiscoveredTests, TestRunner};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

impl PreparedTestPlanRequest {
    pub fn source_store(&self) -> &no_mistakes_core::codebase::ts_source::SourceStore {
        &self.sources
    }

    /// The unread pages that can hide a test from this plan.
    pub fn unread_markdown(
        &self,
        graph: &no_mistakes_core::codebase::dependencies::graph::DepGraph,
    ) -> Vec<no_mistakes_core::tests::unread_markdown::UnreadPage> {
        if self.changed_files.is_empty()
            && self.collected.deleted.is_empty()
            && self.args.entrypoints.is_empty()
        {
            return Vec::new();
        }
        no_mistakes_core::tests::unread_markdown::unread_pages_with_dependents(
            &self.root_visible_paths,
            &self.sources,
            graph,
        )
    }

    pub fn changes_input(&self) -> Option<&crate::plan::changes::ChangesInput> {
        self.changes_input.as_ref()
    }

    pub fn planning_changed_files(&self, framework: Option<TestFramework>) -> Vec<PathBuf> {
        // Prepared resource candidates already include deleted files. Trace their
        // graph nodes even though the files no longer pass the existence check.
        let swift_removed =
            matches!(framework, Some(TestFramework::Swift)).then(|| crate::plan::import_deletions(self));
        let removed = swift_removed
            .as_ref()
            .unwrap_or(&self.collected.deleted)
            .iter()
            .filter(|path| match framework {
                // A copied SwiftPM directory can contain files of any extension.
                Some(TestFramework::Swift) => true,
                Some(TestFramework::Python) => !path.extension().is_some_and(|ext| ext == "py"),
                Some(TestFramework::Go) => {
                    !path.extension().is_some_and(|ext| ext == "go")
                        && !path.file_name().is_some_and(|name| name == "go.mod")
                }
                _ => false,
            });
        // Manual inputs normally trace the canonical target. A reader can
        // depend on the link itself, e.g. resolve().with_name("sibling").
        let links = self.collected.inventory_files.iter().filter(|path| {
            matches!(
                framework,
                None | Some(TestFramework::Python | TestFramework::Go)
            ) && !self.collected.manual_aliases.is_empty()
                && self.collected.manual_aliases.contains_key(
                    &no_mistakes_core::codebase::ts_source::relative_slash_path(&self.root, path),
                )
        });
        let copies = self
            .dotnet_facts()
            .filter(|_| framework == Some(TestFramework::Dotnet))
            .map(|facts| facts.missing_copies(&self.collected.files, &self.changed_files));
        self.changed_files
            .iter()
            .chain(copies.iter().flatten())
            .chain(links)
            .chain(removed)
            .filter(|path| {
                let swift_handled = matches!(framework, None | Some(TestFramework::Swift))
                    && (self.swift_resolved_analysis.handles(path)
                        || self.swift_manifest_analysis.handles(path));
                let dotnet_handled = matches!(framework, None | Some(TestFramework::Dotnet))
                    && self.dotnet_dependency_analysis.handles(path);
                // Package analysis suppresses broad triggers only. Both planners
                // still need the manifest as a graph root for direct readers.
                !(swift_handled || dotnet_handled)
            })
            .cloned()
            .collect()
    }
    pub fn is_dependency_only_manifest(
        &self,
        path: &Path,
        framework: Option<TestFramework>,
    ) -> bool {
        (super::javascript_dependency_framework(framework)
            && self.package_manifest_analysis.handles(path))
            || (matches!(framework, None | Some(TestFramework::Swift))
                && self
                    .swift_manifest_analysis
                    .dependency_only_files()
                    .contains(path))
    }

    pub fn framework_discovery_count(&self) -> usize {
        self.framework_discoveries.load(Ordering::Relaxed)
    }

    pub fn test_filter(&self) -> &no_mistakes_core::codebase::test_filter::TestFileFilter {
        &self.test_filter
    }

    pub fn discover_tests(&self, framework: TestFramework) -> Result<DiscoveredTests> {
        let mut cache = self
            .discovered_tests
            .lock()
            .expect("prepared test-discovery cache mutex poisoned");
        cache
            .entry(framework)
            .or_insert_with(|| {
                self.framework_discoveries.fetch_add(1, Ordering::Relaxed);
                no_mistakes_core::codebase::test_discovery::discover_tests_from_prepared_projects(
                    &self.root,
                    &self.config,
                    test_runner(framework),
                    self.test_projects_for(framework),
                    &self.root_visible_paths,
                    &self.tsconfig,
                    Some(&self.sources),
                )
                .map(|mut discovered| {
                    // Automatic test discovery follows regular files, matching the pre-snapshot
                    // behavior without a live `is_file` pass. Explicit changed paths remain
                    // authoritative and are handled separately by the planner.
                    discovered.tests.retain(|path| {
                        self.visible_paths
                            .classification_for(&self.root, path)
                            .is_some_and(|classification| classification.target_is_file())
                    });
                    if framework == TestFramework::Python {
                        configure_python_tests(
                            &self.root,
                            &self.sources,
                            &self.config.tests.python,
                            &mut discovered,
                        );
                    }
                    discovered
                        .targets_by_path
                        .retain(|path, _| discovered.tests.binary_search(path).is_ok());
                    discovered
                        .matcher_fallback_projects_by_path
                        .retain(|path, _| discovered.targets_by_path.contains_key(path));
                    discovered
                })
                .map_err(|error| format!("{error:#}"))
            })
            .clone()
            .map_err(anyhow::Error::msg)
    }

    pub fn discover_runner_tests(&self, runner: TestRunner) -> Result<DiscoveredTests> {
        self.discover_tests(test_framework(runner))
    }

    /// Returns a config fallback only when the changed effective config
    /// changes this framework. An unreadable historical endpoint deliberately
    /// remains conservative and falls back for the changed config.
    pub fn framework_config_trigger(&self, framework: TestFramework) -> Option<(String, PathBuf)> {
        let trigger_file =
            config_invalidation::changed_config_path(&self.args, &self.root, &self.collected)?;
        let comparison = self.config_invalidation.get_or_init(|| {
            config_invalidation::compare_changed_config(
                &self.args,
                &self.root,
                &self.collected,
                self.root_visible_paths(),
                &self.sources,
            )
            .map_err(|error| format!("{error:#}"))
        });
        match comparison {
            Ok(Some(invalidation)) if invalidation.framework_changed(framework) => {
                Some(invalidation.trigger())
            }
            Ok(Some(_)) | Ok(None) => None,
            // The caller explicitly opted into global configuration fallback;
            // without two complete valid endpoints we cannot safely suppress it.
            Err(_) => Some((
                format!(
                    "Global configuration file changed: {}",
                    plan::relative_path(&self.root, &trigger_file)
                ),
                trigger_file,
            )),
        }
    }

    pub fn requested_runner_projects(
        &self,
        runner: TestRunner,
    ) -> Result<Vec<no_mistakes_core::codebase::test_discovery::PreparedRunnerProject>> {
        self.prepared_test_projects
            .requested_runner_projects(runner)
    }
}
