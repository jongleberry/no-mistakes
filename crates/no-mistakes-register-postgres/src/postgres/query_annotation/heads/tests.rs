use super::{AnnotationHeads, Span};
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use oxc_ast::ast::Program;
pub(super) fn collect_with_helpers(
    program: &Program<'_>,
    ts: &TsFileFacts,
    executor_calls: impl Iterator<Item = Span>,
    candidates: &no_mistakes_core::fx::FxHashSet<Span>,
    include_all_calls: bool,
    helpers: bool,
) -> AnnotationHeads {
    super::collect_prepared(
        program,
        ts,
        super::HeadCallSpans {
            file_queries: Vec::new(),
            forwarded_sql_slots: Default::default(),
            confirmed: executor_calls.collect(),
            pending: Default::default(),
        },
        candidates,
        include_all_calls,
        helpers,
        None,
    )
}

#[path = "coverage_projection_behavior_tests.rs"]
mod coverage_projection_behavior_tests;
#[path = "source_prerequisite_tests.rs"]
mod source_prerequisite_tests;
