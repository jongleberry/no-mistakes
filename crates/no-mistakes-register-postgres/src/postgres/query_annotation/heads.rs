use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::check_facts::{
    sql_source_prerequisites::source_error, CheckFileFacts,
};
use no_mistakes_core::codebase::ts_source::{facts::TsFileFacts, FileIdMap};
pub use no_mistakes_postgres_engine::query_annotation::heads::{
    has_builtin_import, prepare_loop_heads, AnnotationHeads, HeadCallSpans, HeadProof,
};
use no_mistakes_postgres_engine::query_annotation::heads::{
    HeadFile, HeadHost, HeadInput, PreparedLoopHeads, Span,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;
mod record_failures;

#[repr(transparent)]
pub(super) struct HeadsHost<'a>(pub(super) &'a mut FileIdMap<CheckFileFacts>);

pub(crate) fn project(
    files: &mut FileIdMap<CheckFileFacts>,
    resolve: impl Fn(&str, &Path) -> Option<PathBuf>,
) {
    let mut host = HeadsHost(files);
    no_mistakes_postgres_engine::query_annotation::heads::project(&mut host, resolve);
}

fn view(file: &CheckFileFacts) -> HeadFile<'_> {
    HeadFile {
        heads: file.postgres().query_annotation_heads.as_deref(),
        module: file.ts.module_bindings.as_deref(),
        imports: &file.ts.imports,
        failed: source_error(file).is_some(),
    }
}
impl HeadHost for HeadsHost<'_> {
    fn iter(&self) -> impl Iterator<Item = (&PathBuf, HeadFile<'_>)> {
        self.0.iter().map(|(path, file)| (path, view(file)))
    }
    fn get(&self, path: &Path) -> Option<HeadFile<'_>> {
        self.0.get(path).map(view)
    }
    fn heads_mut(&mut self, path: &Path) -> Option<&mut AnnotationHeads> {
        self.0
            .get_mut(path)?
            .postgres_if_present_mut()?
            .query_annotation_heads
            .as_mut()
            .map(Arc::make_mut)
    }
    fn record(&mut self, path: &Path, span: Span, failures: std::collections::BTreeSet<PathBuf>) {
        record_failures::record(self.0, path, span, failures);
    }
}
pub(crate) fn collect_prepared(
    program: &oxc_ast::ast::Program<'_>,
    ts: &TsFileFacts,
    executor_calls: HeadCallSpans,
    candidates: &no_mistakes_core::fx::FxHashSet<Span>,
    include_all_calls: bool,
    helpers: bool,
    prepared: Option<PreparedLoopHeads>,
) -> AnnotationHeads {
    let input = HeadInput {
        module_bindings: ts.module_bindings.clone(),
        parse_error: ts.parse_error.clone(),
        operational_error: ts.operational_error.clone(),
        fatal_parse_error: ts.fatal_parse_error,
    };
    no_mistakes_postgres_engine::query_annotation::heads::collect_prepared(
        program,
        &input,
        executor_calls,
        candidates,
        include_all_calls,
        helpers,
        prepared,
    )
}
#[cfg(test)]
#[path = "heads/import_gate/cov_p2_tests.rs"]
mod import_gate_tests;
#[cfg(test)]
mod literal_helper_tests;
#[cfg(test)]
mod resolve_boundary_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod trusted_append_tests;

#[cfg(test)]
mod builtin_literal_helper_tests;
