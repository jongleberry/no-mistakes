use super::{should_store_source, CheckFactVariant, CheckFileFacts};
use crate::codebase::ts_source::facts::collect::{collect_file_facts_from_program, components};
use std::path::Path;
use std::sync::Arc;

/// Share the projected program across check requests. Keep raw markup facts
/// (including Storybook and suppressions) alongside the graph projection.
pub(super) fn project(
    session: &crate::codebase::analysis_session::AnalysisSession,
    path: &Path,
    source: &Arc<str>,
    variants: &[CheckFactVariant<'_>],
    results: &mut [Option<CheckFileFacts>],
) {
    let mut selected = variants
        .iter()
        .zip(results)
        .filter(|(v, _)| v.plan.component_script(path))
        .peekable();
    if selected.peek().is_none() {
        return;
    }
    let Some(projection) = components::project(path, source, true) else {
        return;
    };
    let projected = Arc::from(projection.text);
    let result = session.with_recovered_component_program(
        path,
        &projected,
        projection.jsx,
        projection.allow_return,
        |program, parsed, error| {
            for (variant, result) in selected.by_ref() {
                let plan = variant.plan;
                let stored = (plan.graph.source || should_store_source(plan, path))
                    .then(|| Arc::clone(source));
                let mut ts = collect_file_facts_from_program(
                    path,
                    super::super::plan::ts_extract_plan(
                        variant.root,
                        plan,
                        path,
                        variant.playwright,
                    ),
                    &super::super::plan::ts_extract_context(variant.root, plan),
                    parsed,
                    program,
                    None,
                    stored.clone(),
                );
                ts.component_scripts = projection.scripts.clone();
                ts.component_resource_gap = ts
                    .component_resource_gap
                    .or_else(|| projection.gap.clone())
                    .or_else(|| error.clone());
                let file = result.get_or_insert_with(CheckFileFacts::default);
                file.ts = Arc::new(ts);
                file.source = stored;
                file.parsed = true;
            }
        },
    );
    if let Err(error) = result {
        for (_, result) in selected {
            let file = result.get_or_insert_with(CheckFileFacts::default);
            Arc::make_mut(&mut file.ts).operational_error = Some(error.to_string());
        }
    }
}
