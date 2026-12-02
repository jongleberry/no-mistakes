use crate::codebase::ts_source::facts::domain::ProjectHttpCall;
use crate::fetch::types::SkippedHttpHelperCall;

#[derive(Default)]
struct GraphFactDiagnostics {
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
