use super::super::closure::PreparedGraph;
use super::super::{PreparedTestPlanRequest, TestFramework};
use no_mistakes_core::codebase::dependencies::graph::NodeId;
use no_mistakes_core::tests::Warning;
use std::path::{Path, PathBuf};

impl PreparedTestPlanRequest {
    /// Another framework's plan can share this graph and catalog, so tsconfig
    /// diagnostics ask only for the files behind these tests (plus configured
    /// route files). Parse errors cannot be filtered to reached files because
    /// the broken file may be the one that lost the edge. Cargo follows crate
    /// targets, never TypeScript or JavaScript.
    pub(super) fn native_warnings(
        &self,
        framework: TestFramework,
        prepared: &PreparedGraph,
    ) -> Vec<Warning> {
        if framework == TestFramework::Cargo {
            return Vec::new();
        }
        let tests = self
            .discover_tests(framework)
            .map(|discovered| discovered.tests)
            .unwrap_or_default()
            .into_iter()
            .map(NodeId::file)
            .collect::<Vec<_>>();
        let reached = prepared.graph.deps_of(&tests, None, None);
        let indexable = prepared.graph_files.indexable();
        let mut files = reached
            .iter()
            .filter_map(|entry| entry.node.as_file())
            .filter(|file| no_mistakes_core::codebase::dependencies::extract::is_indexable(file))
            .collect::<Vec<&Path>>();
        let reached_indexable = !files.is_empty();
        if self.prepared_graph_config.has_project_routes() {
            files.extend(
                indexable
                    .iter()
                    .filter(|file| {
                        self.prepared_graph_config
                            .route_file_may_serve(&self.root, file)
                    })
                    .map(PathBuf::as_path),
            );
        }
        let mut warnings = self.warnings_for(self.tsconfig_catalog.diagnostics_for(&files));
        if self.native_can_depend_on_scripts(framework, reached_indexable) {
            warnings.extend(script_parse_error_warnings(&self.root, &prepared.graph));
        }
        warnings
    }

    fn native_can_depend_on_scripts(
        &self,
        framework: TestFramework,
        reached_indexable: bool,
    ) -> bool {
        if reached_indexable || self.prepared_graph_config.has_kafka_queues() {
            return true;
        }
        if !self.prepared_graph_config.has_ts_route_targets() {
            return false;
        }
        match framework {
            TestFramework::Swift => self.swift_facts().is_some_and(|facts| {
                !facts.unread_files.is_empty()
                    || facts.files.values().any(|file| {
                        file.has_parse_error
                            || !file.http_call_facts.is_empty()
                            || !file.endpoint_paths.is_empty()
                    })
            }),
            TestFramework::Dotnet => self.dotnet_facts().is_some_and(|facts| {
                !facts.unread_files.is_empty()
                    || facts.files.values().any(|file| {
                        file.has_parse_error
                            || !file.http_calls.is_empty()
                            || !file.http_call_facts.is_empty()
                    })
            }),
            _ => true,
        }
    }
}

pub fn script_parse_error_warnings(
    root: &Path,
    graph: &no_mistakes_core::codebase::dependencies::graph::DepGraph,
) -> Vec<Warning> {
    let mut warnings: Vec<_> = graph
        .script_parse_errors()
        .into_iter()
        .map(|(path, error)| Warning {
            r#type: "source-parse-error".into(),
            file: no_mistakes_invocation::RepoPath::slash_os_display(
                path.strip_prefix(root).unwrap_or(path),
            ),
            line: None,
            message: format!("{error}. Test selection may be incomplete."),
        })
        .collect();
    for (path, gap) in graph.component_resource_gaps() {
        warnings.push(Warning {
            r#type: "source-parse-error".into(),
            file: no_mistakes_invocation::RepoPath::slash_os_display(
                path.strip_prefix(root).unwrap_or(path),
            ),
            line: None,
            message: format!("{gap}. Test selection may be incomplete."),
        });
    }
    warnings
}

pub fn script_graph_warnings(
    root: &Path,
    graph: &no_mistakes_core::codebase::dependencies::graph::DepGraph,
) -> Vec<Warning> {
    let mut warnings = script_parse_error_warnings(root, graph);
    for gap in graph.version_gaps() {
        warnings.push(Warning {
            r#type: "unknown-types-version".into(),
            file: no_mistakes_invocation::RepoPath::slash_os_display(
                gap.reader.strip_prefix(root).unwrap_or(&gap.reader),
            ),
            line: None,
            message: format!("The compiler version is unknown. The plan includes possible targets from typesVersions or types@ conditions of '{}'.", gap.specifier),
        });
    }
    warnings
}
