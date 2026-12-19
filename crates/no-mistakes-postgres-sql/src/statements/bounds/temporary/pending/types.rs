pub(super) fn boolean_type(ty: &sqlparser::ast::DataType) -> Option<bool> {
    use sqlparser::ast::DataType;
    use DataType::{Bool, Boolean, Custom};
    (!matches!(ty, Custom(..))).then_some(matches!(ty, Boolean | Bool))
}

/// Only a single source can supply an unambiguous inherited column.
pub(super) fn copied_columns(
    table: &sqlparser::ast::CreateTable,
    tokens: &[sqlparser::tokenizer::TokenWithSpan],
) -> Option<crate::statement_facts::ColumnAction> {
    use crate::{
        idents::object_name_identity,
        statement_facts::ColumnAction::{CopiedColumns, Inherited, Like, Other},
    };
    use sqlparser::ast::CreateTableLikeKind::{Parenthesized, Plain};
    if let Some(Parenthesized(like) | Plain(like)) = &table.like {
        // The compatibility parser can collapse several LIKE elements.
        if table.inherits.is_some() || !single_like(table, tokens) {
            return Some(CopiedColumns);
        }
        return Some(Like(object_name_identity(&like.name)));
    }
    if let Some([parent]) = table.inherits.as_deref() {
        return Some(Inherited(object_name_identity(parent)));
    }
    // An empty CREATE still replaces a dropped table before ADD COLUMN.
    if table.inherits.is_some()
        || table.partition_of.is_some()
        || table.query.is_some()
        || table.clone.is_some()
    {
        Some(CopiedColumns)
    } else {
        // A fresh pg_temp declaration bounds a guarded LIKE lookup even
        // when none of its explicit columns match the requested name.
        (table.columns.is_empty() || super::super::temporary_name(&table.name)).then_some(Other)
    }
}

/// SQL compatibility rewrites can retain just one LIKE. Check the original
/// statement in the shared token stream before trusting the AST source.
fn single_like(
    table: &sqlparser::ast::CreateTable,
    tokens: &[sqlparser::tokenizer::TokenWithSpan],
) -> bool {
    use sqlparser::{ast::Spanned, tokenizer::Token};
    let position = table.name.span().start;
    let index = tokens.partition_point(|token| token.span.start < position);
    let separator = |token: &sqlparser::tokenizer::TokenWithSpan| token.token == Token::SemiColon;
    let start = tokens[..index]
        .iter()
        .rposition(separator)
        .map_or(0, |i| i + 1);
    let end = tokens[index..]
        .iter()
        .position(separator)
        .map_or(tokens.len(), |i| index + i);
    crate::parse::table_like_copies(&tokens[start..end]).len() == 1
}

pub(super) fn create_name(table: &sqlparser::ast::ObjectName, path: Option<&[String]>) -> String {
    use crate::idents::{object_name_identity, relation_part_key, relation_suffix_key};
    let name = object_name_identity(table);
    match path.and_then(|schemas| schemas.first()) {
        Some(schema) if relation_suffix_key(&name) == name => {
            format!("{}.{name}", relation_part_key(schema))
        }
        _ => name,
    }
}

/// Only a bare source needs the statement-time search-path inventory.
pub(super) fn bare_copy(action: &super::ColumnAction) -> Option<&str> {
    use super::ColumnAction::{Inherited, Like};
    match action {
        Like(source) | Inherited(source)
            if crate::idents::relation_suffix_key(source) == source =>
        {
            Some(source)
        }
        _ => None,
    }
}

/// Bare copies consult only namesakes, including the bare replay marker.
/// Keeping the whole Arc would copy the growing inventory on every CREATE.
pub(super) fn inventory(
    presence: &std::collections::BTreeMap<String, crate::statement_facts::SqlRelationPresence>,
    source: Option<&str>,
    target: Option<&str>,
) -> std::sync::Arc<std::collections::BTreeMap<String, crate::statement_facts::SqlRelationPresence>>
{
    // An unresolved CREATE also needs evidence of pre-existing targets.
    let mut snapshot = std::collections::BTreeMap::new();
    for name in source.into_iter().chain(target) {
        for (key, value) in presence {
            if key.ends_with(name) && crate::idents::relation_suffix_key(key) == name {
                snapshot.insert(key.clone(), value.clone());
            }
        }
    }
    snapshot.into()
}

impl super::TemporaryRelations {
    pub(super) fn create_guard(&mut self, statement: &sqlparser::ast::Statement) -> Option<bool> {
        use crate::statement_facts::SqlRelationPresence as Presence;
        let sqlparser::ast::Statement::CreateTable(table) = statement else {
            return Some(false);
        };
        if table.temporary {
            return None;
        }
        if !table.if_not_exists {
            return Some(false);
        }
        let name = create_name(&table.name, self.state.search_path.as_deref());
        match self.state.pending_ddl.presence.get(&name) {
            Some(Presence::Absent | Presence::RenameCandidate) => Some(true),
            _ => {
                self.track_parents(statement);
                None
            }
        }
    }
}

pub(super) fn drop_action(
    action: super::ColumnAction,
    temporary: Option<&crate::statement_facts::SqlPossibleTemporary>,
    state: &super::super::State,
) -> super::ColumnAction {
    if action == super::ColumnAction::TableDrop
        && temporary.is_some_and(|t| t.uncertain_lifetime)
        && !state.unknown_path
    {
        return super::ColumnAction::PossibleDrop(state.search_path.clone().unwrap_or_default());
    }
    action
}

pub(super) fn mutation_path(
    statement: &sqlparser::ast::Statement,
    temporary: Option<&crate::statement_facts::SqlPossibleTemporary>,
    state: &super::super::State,
) -> Option<Vec<String>> {
    // A live temporary relation ends the search. A drop cannot remove
    // any permanent namesake that follows it, even across DISCARD ALL.
    if let (sqlparser::ast::Statement::Drop { .. }, Some(temp)) = (statement, temporary) {
        return (!temp.uncertain_lifetime).then(|| temp.earlier_schemas.clone());
    }
    (!state.unknown_path).then(|| state.search_path.clone().unwrap_or_default())
}

pub(super) fn temp_first(temp: Option<&crate::statement_facts::SqlPossibleTemporary>) -> bool {
    temp.is_some_and(|t| !t.uncertain_lifetime && t.earlier_schemas.is_empty())
}

pub(super) fn defer_temp(
    state: &super::super::State,
    name: &str,
    temp: Option<&crate::statement_facts::SqlPossibleTemporary>,
    column_change: bool,
) -> bool {
    column_change
        && temp_first(temp)
        && !state.unknown_path
        && state.search_path.as_ref().is_none_or(Vec::is_empty)
        && crate::idents::relation_suffix_key(name) == name
}
