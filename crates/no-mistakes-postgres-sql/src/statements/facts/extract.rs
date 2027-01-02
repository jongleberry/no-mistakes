use super::super::keyed_lookups::KeyedLookupFacts;
use super::{
    bounds, collect_one, dedupe, fallback, grouping, locations, not_exists, policy, query_shapes,
    sweeps, table_keyword, wrappers, writes, Arc, FactOut, HashMap, LifecycleBuilder, PreparedSql,
    PreparedStatements, Spanned, SqlLocationDemand, SqlStatementFileFacts, Statement,
    StatementSources, Tokens,
};
use crate::lock_inventory::{recovery_tokens, Collector};
pub(super) fn extract_from_parsed_and_sources(
    sql: &str,
    prepared_sql: &PreparedSql<'_>,
    statements: &[Statement],
    sources: StatementSources<'_>,
    parse_failed: bool,
    collect_bounds: bool,
    positions: super::super::value::PlaceholderPositions<'_>,
) -> SqlStatementFileFacts {
    locations::work::general_fact_collection();
    let mut resolved =
        crate::source::ResolvedQueries::new(sql, sources.policy.collect_resolved_queries);
    let masked = fallback::mask_quoted_sql(sql);
    let (mut writes, mut json_writes, mut groups) = Default::default();
    let mut keyed_lookups = KeyedLookupFacts::default();
    let parameters = sources.policy.grouping_parameters(positions);
    let mut locations = (sources.locations != SqlLocationDemand::None)
        .then(|| locations::Locations::new(positions.unwrap_or_default(), sources.locations));
    let (mut inserts, mut selects, mut updates, mut deletes, mut triggers) = Default::default();
    let (mut returning_stars, mut bounds, mut mutation_column_uses, mut transformed_column_uses) =
        Default::default();
    let mut insert_n = 0usize;
    let tokens = Tokens::with_prepared(sql, prepared_sql.tokens());
    let has_table_token = tokens.all().iter().any(table_keyword);
    let table_index =
        (collect_bounds || has_table_token).then(|| bounds::TableTokenIndex::new(tokens.all()));
    let mut recovered_indexes = HashMap::new();
    let insert_sources = super::super::lines::InsertSources::with_tokens(sql, &tokens);
    let policy_arbiters = policy::arbiters(prepared_sql);
    let mut out = FactOut {
        policy_arbiters: &policy_arbiters,
        insert_sources: &insert_sources,
        insert_n: &mut insert_n,
        inserts: &mut inserts,
        selects: &mut selects,
        updates: &mut updates,
        deletes: &mut deletes,
        triggers: &mut triggers,
        returning_stars: &mut returning_stars,
        mutation_column_uses: &mut mutation_column_uses,
    };
    let (mut temporary_relations, mut prepared, mut lifecycle) = (
        bounds::TemporaryRelations::default(),
        PreparedStatements::default(),
        LifecycleBuilder::default(),
    );
    let mut lock_inventory = sources.policy.lock_inventory(prepared_sql, statements);
    let inventory_tokens = recovery_tokens(sources.tokens, sources.policy.tokens);
    let starts = sources.policy.statement_locations.unwrap_or_default();
    let mut unknown_explain = Vec::new();
    for (index, source_statement) in statements.iter().enumerate() {
        let recovered_source = sources.recovered_tokens(index);
        let source_has_table =
            recovered_source.is_some_and(|source| source.iter().any(table_keyword));
        let source_index = recovered_source
            .filter(|_| collect_bounds || source_has_table)
            .map(|source| {
                recovered_indexes
                    .entry(Arc::as_ptr(source) as *const () as usize)
                    .or_insert_with(|| bounds::TableTokenIndex::new(source))
            });
        let table_tokens = source_index.map(|index| &*index).or(table_index.as_ref());
        let scope = collect_bounds
            .then(|| table_tokens.map(|index| sources.policy.scope(index, source_statement)))
            .flatten();
        let mut table_cursor = (has_table_token || source_has_table)
            .then(|| table_tokens.map(|index| index.cursor_at(source_statement.span().start)))
            .flatten();
        let first_select = out.selects.len();
        let mut executed = Vec::new();
        let start = starts.get(index).copied();
        wrappers::collect_executed(source_statement, start, &mut executed, &mut unknown_explain);
        for statement in executed {
            if let Some(inventory) = &mut lock_inventory {
                inventory.collect(statement, inventory_tokens(index), |span| {
                    tokens.source_at(span)
                });
            }
            if let Some(locations) = &mut locations {
                locations.collect(statement);
            }
            writes::collect(statement, &mut writes);
            let params = parameters
                .as_ref()
                .filter(|_| sources.grouping_requested(index));
            grouping::collect(statement, &mut groups, params);
            if sources.policy.collect_json_writes {
                super::super::json_writes::collect(statement, &mut json_writes);
            }
            let complete = sources.statement_is_complete(index);
            if complete {
                keyed_lookups.collect(statement, &sources.policy);
            }
            let location_tokens = sources.location_tokens(index, tokens.all());
            super::super::transformed_predicates::collect(
                statement,
                positions,
                location_tokens,
                &mut transformed_column_uses,
            );
            let parsed = sources.parsed_tokens(index, tokens.all());
            resolved.collect(statement, parsed, starts.get(index), complete);
            collect_one(
                sql,
                (location_tokens, parsed),
                statement,
                positions,
                table_cursor.as_mut(),
                &mut out,
            );
            if let Some(scope) = &scope {
                let statement_start =
                    table_tokens.and_then(|index| index.statement_start_at(statement.span().start));
                let (first_bound, view_reads) = lifecycle.collect(
                    statement,
                    statement_start,
                    scope,
                    positions,
                    &temporary_relations,
                    &mut bounds,
                );
                prepared.apply(
                    source_statement,
                    statement,
                    &mut temporary_relations,
                    &mut bounds[first_bound..],
                    view_reads.as_ref(),
                    None,
                );
            }
        }
        sources.retain_complete_selects(index, first_select, out.selects);
        if scope.is_some() {
            prepared.record(source_statement);
            lifecycle.finish_batch(source_statement);
        }
    }
    dedupe::exists_set_operations(&mut selects);
    let mut index_probes = Default::default();
    let probes = sources
        .policy
        .collect_index_probes
        .then_some(&mut index_probes);
    let (limit_uses, sweeps, range_sweeps) = sweeps::collect(
        &tokens,
        statements,
        positions.unwrap_or_default(),
        positions.is_some(),
        probes,
    );
    let parse_failed = parse_failed || !unknown_explain.is_empty();
    let mut facts = SqlStatementFileFacts {
        lock_writes: sources.locks(statements, positions, prepared_sql, lock_inventory.as_ref()),
        lookup_step: sources.lookup(statements, positions, parse_failed),
        writes,
        json_writes,
        duplicate_keyed_lookups: keyed_lookups.duplicates,
        view_uses: keyed_lookups.view_uses,
        grouping_queries: groups,
        plan_queries: policy::plan_queries(prepared_sql, statements, &sources),
        inserts,
        selects,
        resolved_queries: resolved.facts,
        index_probes,
        updates,
        deletes,
        triggers,
        returning_stars,
        mutation_column_uses,
        transformed_column_uses,
        offset_uses: super::super::super::offset::offset_facts_prepared(prepared_sql, statements).0,
        bounds,
        lifecycle: lifecycle.finish(),
        limit_uses,
        sweeps,
        range_sweeps,
        query_shapes: query_shapes::collect(statements, &sources, tokens.all(), positions),
        parse_failed,
        parse_failures: wrappers::merge_parse_failures(sources.parse_failures, unknown_explain),
        insert_keyword_count: fallback::replayable_inserts(&masked, statements, tokens.all()),
        has_top_level_not_exists: not_exists::has_top_level_conjunctive_not_exists(&masked),
        ..Default::default()
    };
    policy::apply(sql, prepared_sql, statements, sources.policy, &mut facts);
    Collector::finish_projection(lock_inventory, &mut facts, statements);
    let args = (sql, statements, positions, sources.recovery);
    super::finish_locations(
        locations, &mut facts, &tokens, args.0, args.1, args.2, args.3,
    );
    facts
}
