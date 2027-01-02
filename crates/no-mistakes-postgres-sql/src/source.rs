//! Standalone source facts: one prepared token inventory, one AST per statement.

pub(crate) mod adjacent_strings;
mod alter;
mod batch_pool;
#[doc(hidden)]
pub use batch_pool::install as install_source_batch;
pub use batch_pool::record_global_rayon_threads;
mod begin_atomic;
#[doc(hidden)]
pub use begin_atomic::conceal_body_keyword;
pub(crate) use begin_atomic::conceal_nested_body_keywords;
mod body;
mod catalog_routines;
#[doc(hidden)]
pub use catalog_routines::{catalog_atomic_close, inline_language_keyword, inline_return_keyword};
mod columns;
mod completeness;
mod conflict_calls;
#[doc(hidden)]
pub use conflict_calls::PolicyArbiter;
pub(super) use conflict_calls::{
    parse_program as parse_conflict_program, recover as recover_conflict_calls,
};
mod conditional;
mod conditional_partial;
mod conditional_source;
mod constraint_spans;
mod copy_stdin;
pub(crate) mod ddl;
mod diagnostics;
mod dialect;
pub(crate) use dialect::{dialect_for, ProceduralDialect};
mod drop_facts;
mod execute;
mod execute_preparation;
mod expression_children;
mod expression_identity;
mod expression_roots;
mod expressions;
mod index_only;
mod indexes;
mod insert;
mod locations;
mod metadata;
mod metadata_preparation;
mod parsing;
mod procedural;
mod procedure_head;
pub(crate) use procedure_head::{procedural as procedural_header, procedure_keyword};
mod procedural_classify;
pub(crate) use procedural_classify::{plpgsql_label_word, stored_plpgsql_label};
mod procedural_label;
pub(crate) use procedural_label::plpgsql_opening_label;
mod procedural_occurrences;
mod procedural_omit;
mod procedural_prepare;
mod procedural_walk;
mod projection;
mod query;
pub(crate) use query::ResolvedQueries;
mod recovery;
mod type_facts;
mod types;
mod wrappers;
pub use types::*;
pub(crate) use wrappers::atomic_body_end;
#[doc(hidden)]
pub use wrappers::explain_execution;
pub(crate) use wrappers::prepare as prepare_explain_aliases;

/// Parse source text without a repository scan, catalog, or database connection.
pub fn parse_postgres_source(source: &PostgresSqlSource) -> PostgresSqlFacts {
    let locations = locations::Locations::new(&source.sql);
    let prepared = super::parse::prepare_postgres_tokens(&source.sql);
    parsing::collect_program(source, prepared, &locations, 0, false)
}

/// Batch independent sources while preserving input order and per-source ownership.
pub fn parse_postgres_sources(sources: &[PostgresSqlSource]) -> Vec<PostgresSqlFacts> {
    parse_postgres_sources_with_jobs(sources, 0)
}

/// Fallible batch parse that propagates worker pool creation failures.
pub fn try_parse_postgres_sources(
    sources: &[PostgresSqlSource],
) -> anyhow::Result<Vec<PostgresSqlFacts>> {
    try_parse_postgres_sources_with_jobs(sources, 0)
}

#[doc(hidden)]
pub fn parse_postgres_sources_with_jobs(
    sources: &[PostgresSqlSource],
    jobs: usize,
) -> Vec<PostgresSqlFacts> {
    try_parse_postgres_sources_with_jobs(sources, jobs)
        .expect("create PostgreSQL source worker pool")
}

#[doc(hidden)]
pub fn try_parse_postgres_sources_with_jobs(
    sources: &[PostgresSqlSource],
    jobs: usize,
) -> anyhow::Result<Vec<PostgresSqlFacts>> {
    use rayon::prelude::*;
    batch_pool::install(jobs, || {
        sources.par_iter().map(parse_postgres_source).collect()
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2, nm_shard_postgres_source)))]
mod tests;
