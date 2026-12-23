use super::SqlInsertFact;
use crate::schema::relation_name;
use sqlparser::ast::{Insert, OnConflictAction, OnInsert, Statement, TableObject};
use sqlparser::tokenizer::{Location, TokenWithSpan};

pub(super) fn apply_policy_arbiter(
    insert: &Insert,
    fact: &mut SqlInsertFact,
    arbiters: &crate::fx::FxHashMap<Location, super::SqlConflictArbiter>,
) {
    if let (Some(conflict), Some(arbiter)) = (
        fact.on_conflict.as_mut(),
        arbiters.get(&insert.insert_token.0.span.start),
    ) {
        conflict.arbiter = arbiter.clone();
    }
}

pub(super) fn from_statement_at(
    sources: &super::lines::InsertSources<'_>,
    statement: &Statement,
    n: usize,
    tokens: &[TokenWithSpan],
    positions: super::value::PlaceholderPositions<'_>,
) -> Option<SqlInsertFact> {
    match statement {
        Statement::Insert(insert) => Some(from_insert_prepared(
            sources, insert, n, true, tokens, positions,
        )),
        _ => None,
    }
}

pub(super) fn from_insert_prepared(
    sources: &super::lines::InsertSources<'_>,
    insert: &Insert,
    n: usize,
    executed: bool,
    tokens: &[TokenWithSpan],
    positions: super::value::PlaceholderPositions<'_>,
) -> SqlInsertFact {
    let (table, catalog_table) = match &insert.table {
        TableObject::TableName(name) => (
            relation_name(name),
            crate::idents::catalog_object_name(name).unwrap_or_default(),
        ),
        _ => (String::new(), String::new()),
    };
    let target_columns: Vec<_> = insert
        .columns
        .iter()
        .map(super::value::column_name)
        .collect();
    // Only a `DO UPDATE` reads these names, so only it pays for the file search.
    let variables_win = matches!(
        &insert.on,
        Some(OnInsert::OnConflict(conflict))
            if matches!(conflict.action, OnConflictAction::DoUpdate(_))
    ) && sources.variables_win();
    let names = super::value::conflict_assignment::TargetNames::of(insert, variables_win);
    let assignments = insert_assignments(
        sources,
        insert,
        n,
        (tokens, positions, &names),
        &target_columns,
    );
    SqlInsertFact {
        table,
        catalog_table,
        line: sources.line(insert, n),
        column: sources.column(insert, n),
        executed,
        guarded_select: insert
            .source
            .as_deref()
            .is_some_and(super::not_exists::query_is_guarded),
        on_conflict: match &insert.on {
            Some(OnInsert::OnConflict(conflict)) => {
                Some(from_conflict(conflict, tokens, positions, &names))
            }
            _ => None,
        },
        target_columns,
        overwritten_columns: overwritten_columns(insert),
        assignments,
    }
}

fn from_conflict(
    conflict: &sqlparser::ast::OnConflict,
    tokens: &[TokenWithSpan],
    positions: super::value::PlaceholderPositions<'_>,
    names: &super::value::conflict_assignment::TargetNames,
) -> super::SqlOnConflictFact {
    let arbiter = super::conflict::arbiter(&conflict.conflict_target);
    match &conflict.action {
        OnConflictAction::DoNothing => super::SqlOnConflictFact {
            action: super::SqlOnConflictAction::DoNothing,
            arbiter,
            assignments: Vec::new(),
            where_proof: Default::default(),
            copies_conflict_keys_only: false,
        },
        OnConflictAction::DoUpdate(update) => super::SqlOnConflictFact {
            action: super::SqlOnConflictAction::DoUpdate,
            arbiter,
            assignments: super::value::from_assignments_at(
                &update.assignments,
                tokens,
                positions,
                names,
            ),
            where_proof: super::conflict::where_proof_at(update.selection.as_ref(), positions),
            copies_conflict_keys_only: super::conflict::copies_conflict_keys_only(
                conflict,
                &update.assignments,
            ),
        },
    }
}

fn insert_assignments(
    sources: &super::lines::InsertSources<'_>,
    insert: &Insert,
    n: usize,
    (tokens, positions, names): (
        &[TokenWithSpan],
        super::value::PlaceholderPositions<'_>,
        &super::value::conflict_assignment::TargetNames,
    ),
    target_columns: &[String],
) -> Vec<super::SqlAssignmentFact> {
    if has_overriding_user_value(sources, insert, n) {
        return Vec::new();
    }
    let set = super::value::from_assignments_at(&insert.assignments, tokens, positions, names);
    if set.is_empty() {
        super::insert_source::from_insert_at(insert, target_columns, positions)
    } else {
        set
    }
}

fn has_overriding_user_value(
    sources: &super::lines::InsertSources<'_>,
    insert: &Insert,
    n: usize,
) -> bool {
    let masked = super::fallback::mask_quoted_sql(sources.for_insert(insert, n));
    let tokens = masked
        .split_whitespace()
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>()
        .join(" ");
    tokens.contains("overriding user value")
}

fn overwritten_columns(insert: &Insert) -> Vec<String> {
    if insert
        .columns
        .iter()
        .any(|name| !matches!(name.0.as_slice(), [part] if part.as_ident().is_some()))
    {
        return Vec::new();
    }
    let Some(OnInsert::OnConflict(conflict)) = &insert.on else {
        return Vec::new();
    };
    let OnConflictAction::DoUpdate(update) = &conflict.action else {
        return Vec::new();
    };
    update
        .assignments
        .iter()
        .flat_map(super::value::overwritten_columns)
        .collect()
}
