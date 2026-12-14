use super::{SchemaProvenance, SchemaState, SqlQualifiedName};
use crate::idents::stored_identifier;

// COMMENT cannot create a relation, but a successful write can witness an
// existing table from an omitted migration. Only a matching cascade needs it.
pub(super) fn record(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    unknown_path: bool,
    provenance: &SchemaProvenance,
) {
    let targets = state
        .comment_targets
        .entry(stored_identifier(&table.name).to_owned())
        .or_default();
    let step = provenance.replay_step.unwrap_or_default();
    if let Some(schema) = &table.schema {
        let target = targets.entry(schema.clone()).or_default();
        target.last = step;
        target.qualified = Some(step);
    } else if unknown_path {
        targets.entry("$user".into()).or_default().last = step;
    } else {
        for schema in &state.search_path {
            targets.entry(schema.clone()).or_default().last = step;
        }
    }
}

pub(in crate::schema_state::replay) fn may_drop_commented_table(
    state: &SchemaState,
    table: &SqlQualifiedName,
) -> bool {
    let Some(targets) = state.comment_targets.get(stored_identifier(&table.name)) else {
        return false;
    };
    let possible = |schema: &str| {
        let key = (schema.to_owned(), table.name.clone());
        let start = state
            .comment_schema_start
            .get(schema)
            .copied()
            .unwrap_or_default();
        let dropped = state.dropped_tables.get(&key);
        // An omitted migration may have recreated this exact table. A later
        // qualified write proves more than an ambiguous search-path candidate.
        if targets
            .get(schema)
            .and_then(|target| target.qualified)
            .is_some_and(|step| {
                step >= start
                    && dropped.is_none_or(|at| at.replay_step.is_none_or(|drop| step > drop))
            })
        {
            return true;
        }
        // A multi-schema lookup can still exclude an individual dropped
        // candidate. Every PostgreSQL table also creates a row type, so an
        // intact fresh schema inventory can rule out the name altogether.
        if dropped.is_some()
            || (!state.relations.contains_key(&key)
                && state.fresh_schema_excludes_type(schema, &table.name))
        {
            return false;
        }
        targets
            .get(schema)
            .is_some_and(|target| target.last >= start)
            || (schema != "pg_temp"
                && targets
                    .get("$user")
                    .is_some_and(|target| target.last >= start))
    };
    if let Some(schema) = &table.schema {
        return possible(schema);
    }
    super::effective_search_path(state).iter().any(|schema| {
        possible(schema) || (schema == "$user" && targets.keys().any(|owner| possible(owner)))
    })
}
