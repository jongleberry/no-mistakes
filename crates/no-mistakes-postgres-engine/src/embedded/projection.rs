use super::{
    executor_bindings, scoped_bindings, walk, EmbeddedSqlFileFacts, EmbeddedSqlOptions,
    ExportTrust, ImportDemand,
};
use oxc_ast::ast::Program;
use std::path::Path;
mod assemble;
mod objects;
use assemble::assemble;

pub fn extract_embedded_sql_from_program_with_projections(
    path: &Path,
    program: &Program<'_>,
    source: &str,
    options: &EmbeddedSqlOptions,
    demand: (bool, bool),
) -> EmbeddedSqlFileFacts {
    let mut scoped = scoped_bindings::collect(program, options);
    extract_with_scopes(path, program, source, options, demand, &mut scoped)
}

pub fn extract_with_scopes(
    path: &Path,
    program: &Program<'_>,
    source: &str,
    options: &EmbeddedSqlOptions,
    (head_calls_only, exact_sql_origins): (bool, bool),
    scoped: &mut scoped_bindings::ScopedCollection,
) -> EmbeddedSqlFileFacts {
    extract_with_scope_demand(
        path,
        program,
        source,
        options,
        SqlProjectionDemand {
            head_calls_only,
            exact_sql_origins,
            ..Default::default()
        },
        scoped,
    )
}

#[doc(hidden)]
#[derive(Clone, Copy, Default)]
pub struct SqlProjectionDemand<'a> {
    /// Shared across passes and profile walks of one file with the same tags and `head_calls_only`.
    pub functions: Option<&'a std::cell::OnceCell<walk::resolve::functions::LocalFunctions>>,
    pub shared: Option<&'a walk::SharedWalkInputs>,
    pub reuse_signals: Option<&'a walk::WalkReuseSignals>,
    /// Module-level UTF-8 reads keyed by the initializer's start offset.
    pub file_queries: Option<&'a std::collections::HashMap<u32, std::sync::Arc<str>>>,
    pub head_calls_only: bool,
    pub exact_sql_origins: bool,
    pub ratchet_member_sql: bool,
    /// Treat exported literal `as const` arrays as unwritten.
    pub trust_exported_literals: bool,
}

#[doc(hidden)]
pub fn extract_with_scope_demand(
    path: &Path,
    program: &Program<'_>,
    source: &str,
    options: &EmbeddedSqlOptions,
    demand: SqlProjectionDemand<'_>,
    scoped: &mut scoped_bindings::ScopedCollection,
) -> EmbeddedSqlFileFacts {
    record_embedded_collection!();
    let bindings = executor_bindings(program, options);
    let collect = |scoped: &scoped_bindings::ScopedCollection, demand| {
        walk::collect_calls(
            program,
            source,
            &bindings,
            &scoped.executors,
            &scoped.spans,
            options,
            demand,
        )
    };
    let collected = collect(scoped, demand);
    // The same parse, walked again, for the request-wide importer check to
    // accept or drop. Only files that execute SQL and export such a list pay.
    let executes = !collected.calls.is_empty() || !collected.pending_calls.is_empty();
    let names = if demand.head_calls_only || !executes {
        Vec::new()
    } else {
        walk::eligible_exports(program)
    };
    let trusted = (!names.is_empty()).then(|| {
        let demand = SqlProjectionDemand {
            trust_exported_literals: true,
            ..demand
        };
        collect(scoped, demand)
    });
    scoped.prune_unused_diagnostic_candidates(&collected.undeclared_executor_types);
    let candidates = std::mem::take(&mut scoped.candidates);
    let spans = std::mem::take(&mut scoped.spans);
    let finish = |collected| {
        let ratchet = demand.ratchet_member_sql;
        assemble(
            path,
            program,
            options,
            &bindings,
            &scoped.executors,
            ratchet,
            collected,
        )
    };
    let mut facts = finish(collected);
    if let Some(trusted) = trusted {
        let mut alternative = finish(trusted);
        alternative.pending_relative.candidates = candidates.clone();
        alternative.pending_relative.spans = spans.clone();
        if alternative.calls != facts.calls
            || alternative.pending_relative.calls != facts.pending_relative.calls
        {
            facts.pending_relative.export_trust = Some(Box::new(ExportTrust {
                names,
                facts: alternative,
            }));
        }
    }
    if executes && !demand.head_calls_only {
        let requests = walk::import_requests(&facts, program);
        if !requests.is_empty() {
            facts.pending_relative.imports = Some(Box::new(ImportDemand { requests }));
        }
    }
    facts.pending_relative.candidates = candidates;
    facts.pending_relative.spans = spans;
    if options.track_explain_write_rollback && !demand.head_calls_only {
        prepare_explain_write_rollback(program, &mut facts, options);
    }
    facts
}

#[doc(hidden)]
pub fn prepare_explain_write_rollback(
    program: &Program<'_>,
    facts: &mut EmbeddedSqlFileFacts,
    options: &EmbeddedSqlOptions,
) {
    // Importer checks may replace the entire file after the AST is gone.
    // Each projection needs flow evidence for its own recovered statements.
    crate::explain_write_rollback::embedded::prepare(program, facts, options);
    if let Some(trust) = &mut facts.pending_relative.export_trust {
        crate::explain_write_rollback::embedded::prepare(program, &mut trust.facts, options);
    }
}
