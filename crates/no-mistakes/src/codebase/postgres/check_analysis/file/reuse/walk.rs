use super::super::file_queries::FileQueries;
use crate::codebase::postgres::embedded::{
    extract_with_scope_demand, scoped_bindings, SharedWalkInputs, SqlProjectionDemand,
    WalkReuseSignals,
};
use crate::codebase::postgres::{EmbeddedSqlFileFacts, EmbeddedSqlOptions, TrustedSqlTag};
use crate::codebase::postgres_analysis::FileInput;
use no_mistakes_postgres_engine::embedded::walk::resolve::functions::LocalFunctions;
use std::cell::OnceCell;
use std::collections::BTreeMap;

type FunctionsKey<'p> = (&'p [TrustedSqlTag], &'p [TrustedSqlTag], bool);

pub(super) struct WalkCtx<'p, 'a> {
    pub(super) file_queries: Option<&'a FileQueries>,
    pub(super) input: FileInput<'a, 'a>,
    pub(super) shared: SharedWalkInputs,
    pub(super) functions_cache: BTreeMap<FunctionsKey<'p>, OnceCell<LocalFunctions>>,
}

pub(super) fn walk_profile<'p>(
    ctx: &mut WalkCtx<'p, '_>,
    scopes: &mut scoped_bindings::PreparedScopes,
    options: &'p EmbeddedSqlOptions,
    head_calls_only: bool,
    signals: &WalkReuseSignals,
) -> (EmbeddedSqlFileFacts, bool) {
    let FileInput {
        path,
        source,
        program,
        plan,
        ..
    } = ctx.input;
    if !scopes.contains_key(options) {
        let mut scope = scoped_bindings::collect(program, options);
        scope.share_declared_types(scopes.values());
        scopes.insert(options.clone(), scope);
    }
    let scope = scopes.get_mut(options).expect("scope was just collected");
    let no_tx = scope.executors.has_no_transactions();
    let functions = ctx
        .functions_cache
        .entry((
            &options.trusted_sql_tags,
            &options.raw_sql_tags,
            head_calls_only,
        ))
        .or_default();
    let facts = extract_with_scope_demand(
        path,
        program,
        source,
        options,
        SqlProjectionDemand {
            functions: Some(functions),
            shared: Some(&ctx.shared),
            reuse_signals: Some(signals),
            file_queries: ctx.file_queries.map(|queries| &queries.reads),
            head_calls_only,
            exact_sql_origins: plan.postgres_grouping,
            ratchet_member_sql: plan.baseline_ratchet,
            ..Default::default()
        },
        scope,
    );
    (facts, no_tx)
}
