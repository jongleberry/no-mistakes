use super::sql_source_prerequisites::with_failed_source;
use super::{CheckFactPlan, CheckFileFacts, PlaywrightFactPlan};
use crate::codebase::ts_source::facts::TsFileFacts;
use std::path::Path;
use std::sync::Arc;
mod plan;
mod prepared_program;
pub(crate) mod production_imports;
mod program;
mod program_walk;
mod variants;
pub(super) use plan::{requires_facts, should_store_source};
use plan::{requires_parse, ts_source};
#[doc(hidden)]
pub use program::collect_file_facts_from_program_with_discovery;
#[doc(hidden)]
pub use program::collect_with_postgres;
pub(crate) use variants::collect_file_fact_variants_from_source_with_session;
#[doc(hidden)]
pub use variants::{collect_file_fact_variants_with_session, CheckFactVariant};
pub(crate) fn is_mdx_file(path: &Path) -> bool {
    path.extension().and_then(|ext| ext.to_str()) == Some("mdx")
}
#[doc(hidden)]
pub fn collect_file_facts_with_request(
    session: super::FactRequest<'_>,
    root: &Path,
    path: &Path,
    plan: &CheckFactPlan,
    playwright: Option<&PlaywrightFactPlan>,
    sources: &crate::codebase::ts_source::SourceStore,
    retain_parse: bool,
) -> Option<CheckFileFacts> {
    crate::codebase::fact_panic::isolate(session.session, path, || {
        collect_file_facts_unchecked(session, root, path, plan, playwright, sources, retain_parse)
    })
    .unwrap_or_else(|error| {
        let source = (plan.graph.source || should_store_source(plan, path))
            .then(|| {
                // `panic_facts` reports the file.
                // ast-grep-ignore: no-discarded-source-read
                crate::codebase::ts_source::SourceStore::read_prepared_or_open(Some(sources), path)
                    .ok()
            })
            .flatten();
        Some(super::file_parse_error::panic_facts(
            root, path, plan, error, source,
        ))
    })
}

fn collect_file_facts_unchecked(
    session: super::FactRequest<'_>,
    root: &Path,
    path: &Path,
    plan: &CheckFactPlan,
    playwright: Option<&PlaywrightFactPlan>,
    sources: &crate::codebase::ts_source::SourceStore,
    retain_parse: bool,
) -> Option<CheckFileFacts> {
    if plan.raw_source && !requires_facts(root, plan, path, playwright) {
        return Some(CheckFileFacts::default());
    }
    if sources.is_auto_import_declaration(path) {
        let symbols = Arc::default();
        return Some(CheckFileFacts {
            ts: Arc::new(TsFileFacts {
                symbols: Some(Arc::clone(&symbols)),
                ..TsFileFacts::default()
            }),
            symbols: (plan.symbols || plan.graph.symbols).then_some(symbols),
            ..CheckFileFacts::default()
        });
    }
    let read = if crate::codebase::dependencies::extract::is_indexable(path) {
        sources.read_source_path(path)
    } else {
        sources.read_path(path)
    };
    let source = match read {
        Ok(source) => source,
        Err(err) => return Some(super::file_parse_error::read_facts(root, path, plan, err)),
    };
    if plan.production_import_paths.contains(path) || plan.component_script(path) {
        return production_imports::collect_variants(
            session,
            root,
            path,
            plan,
            playwright,
            source,
            retain_parse,
        );
    }
    // The historical symbols parse reads everything but .tsx and .jsx as
    // TypeScript: .js, .mjs and .cjs with JSX, or without it when that fails.
    // Query facts need the parse the extension asks for, so take both.
    let query = plan.graph.string_literals
        || plan.graph.static_calls
        || plan.graph.sql_relations
        || plan.graph.erased_imports;
    let normalized = crate::codebase::ts_resolver::normalize_path(path);
    if query && plan.legacy_symbol_paths.contains(&normalized) {
        return production_imports::collect_variants(
            session,
            root,
            path,
            plan,
            playwright,
            source,
            retain_parse,
        );
    }
    collect_file_facts_from_source(
        session,
        root,
        path,
        plan,
        playwright,
        (source, Some(sources)),
        retain_parse,
    )
}
fn duplicate_body_directives(
    plan: &CheckFactPlan,
    path: &Path,
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    panicked: bool,
) -> Option<Arc<[crate::codebase::ts_source::HostDirective]>> {
    plan.test_body_paths.contains(path).then_some(())?;
    crate::codebase::ts_source::SourceStore::read_duplicate_body_directives(
        path, source, program, panicked,
    )
}

include!("file/source.rs");
