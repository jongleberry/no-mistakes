use super::super::{
    discover_tests_from_prepared_projects_with_lang_facts, DiscoveredTests, PreparedTestProjects,
    ProjectTestFilter,
};
use super::{NoMistakesConfig, Path, PathBuf, PreparedProjects, Result, TestRunner, TsConfig};
use crate::codebase::dependencies::graph::VitestSetupProject;
use crate::codebase::dotnet::DotnetFactMap;
use crate::codebase::playwright_facts::integration::RouteOccurrence;
use crate::codebase::swift::SwiftFactMap;
use crate::codebase::ts_source::facts::TsFactMap;
use std::collections::BTreeMap;

impl PreparedProjects for PreparedTestProjects {
    fn discover_tests(
        &self,
        root: &Path,
        config: &NoMistakesConfig,
        runner: TestRunner,
        visible_paths: &[PathBuf],
        tsconfig: &TsConfig,
        sources: &crate::codebase::ts_source::SourceStore,
    ) -> Result<DiscoveredTests> {
        // Post-graph filtering (`apply_filters`) runs after language facts are already collected.
        discover_tests_from_prepared_projects_with_lang_facts(
            root,
            config,
            runner,
            self,
            visible_paths,
            tsconfig,
            Some(sources),
            false,
        )
    }

    fn project_filters(&self) -> Vec<(TestRunner, ProjectTestFilter)> {
        self.project_filters()
    }

    fn graph_facts(&self) -> &TsFactMap {
        self.graph_facts()
    }

    fn graph_route_occurrences(&self) -> &BTreeMap<PathBuf, Vec<RouteOccurrence>> {
        self.graph_route_occurrences()
    }

    fn dotnet_facts(&self) -> Option<&DotnetFactMap> {
        self.dotnet_facts()
    }

    fn swift_facts(&self) -> Option<&SwiftFactMap> {
        self.swift_facts()
    }

    fn vitest_setup_projects(&self) -> Vec<VitestSetupProject> {
        self.vitest_setup_projects()
    }
}
