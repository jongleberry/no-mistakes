use super::{
    executor_bindings, scoped_bindings, walk, EmbeddedSqlFileFacts, EmbeddedSqlOptions,
    ExportTrust, ImportDemand, ImportedLiterals, Path, Program,
};
mod assemble;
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
    pub head_calls_only: bool,
    pub exact_sql_origins: bool,
    pub ratchet_member_sql: bool,
    /// Treat exported literal `as const` arrays as unwritten.
    pub trust_exported_literals: bool,
    /// Members proven for this file's imports, on the second walk.
    pub imported: Option<&'a ImportedLiterals>,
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
    if executes && !demand.head_calls_only && demand.imported.is_none() {
        let requests = walk::import_requests(program);
        if !requests.is_empty() {
            facts.pending_relative.imports = Some(Box::new(ImportDemand {
                requests,
                exact_sql_origins: demand.exact_sql_origins,
                ratchet_member_sql: demand.ratchet_member_sql,
            }));
        }
    }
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
    facts.pending_relative.candidates = candidates;
    facts.pending_relative.spans = spans;
    facts
}
