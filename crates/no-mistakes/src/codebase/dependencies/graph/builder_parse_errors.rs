use crate::codebase::ts_source::facts::domain::ProjectHttpCall;
use crate::codebase::ts_process_spawn::LaunchGap;
use crate::fetch::types::SkippedHttpHelperCall;

#[derive(Default)]
struct GraphFactDiagnostics {
    go: go_graph_facts::GoGraphFacts,
    launch_gaps: Vec<LaunchGap>,
    parse_errors: HashMap<PathBuf, String>,
    skipped_http_helpers: Vec<(PathBuf, Vec<SkippedHttpHelperCall>)>,
}

fn graph_fact_diagnostics(
    fact_plan: TsFactPlan,
    files: &[PathBuf],
    facts: Option<&dyn TsFactLookup>,
) -> GraphFactDiagnostics {
    let mut diagnostics = GraphFactDiagnostics::default();
    let Some(facts) = facts else {
        return diagnostics;
    };
    if fact_plan.is_empty() {
        return diagnostics;
    }
    for path in files {
        let Some(file_facts) = facts.get_ts_facts(path) else {
            continue;
        };
        if let Some(error) = &file_facts.parse_error {
            diagnostics.parse_errors.insert(path.clone(), error.clone());
        }
        let gaps = file_facts.process_spawn_gaps.iter().cloned();
        diagnostics.launch_gaps.extend(gaps);
        if fact_plan.project_http_calls {
            let skipped: Vec<_> = file_facts
                .project_http_calls
                .iter()
                .filter_map(|call| match call {
                    ProjectHttpCall::Route { .. } => None,
                    ProjectHttpCall::Skipped(diagnostic) => Some(*diagnostic),
                })
                .collect();
            if !skipped.is_empty() {
                diagnostics
                    .skipped_http_helpers
                    .push((path.clone(), skipped));
            }
        }
    }
    diagnostics
}

fn record_go_diagnostics(
    inputs: &GraphEdgeBuildInputs<'_>,
    session: &AnalysisSession,
    fact_diagnostics: &mut GraphFactDiagnostics,
) {
    if let Some(options) = inputs
        .config_options
        .filter(|o| inputs.plan.language_frontends && !o.go_modules.is_empty())
    {
        let sources = graph_edge_sources(session, inputs);
        let native = session.lang_frontend_facts(
            inputs.root,
            &inputs.graph_files.all_shared(),
            &lang_config_from_options(options),
            &sources,
        );
        if inputs.plan.correspondence_frontends {
            let symbols = native.correspondence(&sources);
            let go = &mut fact_diagnostics.go;
            go.record_subjects(&native.go, symbols, &inputs.interner);
        }
        fact_diagnostics.go.record_programs(&native.go);
        for path in &native.go.unread_files {
            fact_diagnostics
                .parse_errors
                .insert(path.clone(), "could not read Go source".into());
        }
        for file in native.go.files.values() {
            if let Some(types) = &file.go_types {
                for detail in &types.unsupported_interfaces {
                    fact_diagnostics
                        .go
                        .interface_gaps
                        .push((file.path.clone(), detail.clone()));
                }
                continue;
            }
            fact_diagnostics
                .parse_errors
                .insert(file.path.clone(), "could not parse Go method sets".into());
        }
    }
}

impl DepGraph {
    /// Launches whose folder cannot be read, so they have no process edge.
    pub fn launch_gaps(&self) -> &[LaunchGap] {
        &self.launch_gaps
    }

    /// Links each unreadable launch to every one of `files` that it could name.
    /// For test planning only, where a missed test costs more than an extra one.
    pub fn link_unreadable_launches<'a>(&mut self, files: impl IntoIterator<Item = &'a Path>) {
        if self.launch_gaps.is_empty() {
            return;
        }
        let mut edges = Vec::new();
        for file in files {
            for gap in &self.launch_gaps {
                if gap.spawner != file && gap.could_name(file) {
                    let spawner = NodeId::file(&gap.spawner);
                    edges.push((spawner, NodeId::file(file), EdgeKind::UnreadableLaunch));
                }
            }
        }
        self.append_canonical_edges(edges);
    }
}
