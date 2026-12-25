//! The statements that the replay does not see, because they take no index away.
use super::MovedIndexes;
use no_mistakes_postgres_sql::schema_state::OpaqueTablePresence;
use no_mistakes_postgres_sql::{
    SchemaCoverageCategory as Category, SchemaState, SqlSchemaEvent, SqlSchemaEventKind as Kind,
    SqlSchemaFileFacts, SqlUnanalyzableStatement,
};
use std::borrow::Cow;
use std::collections::BTreeSet;

/// Where an unknown index is renamed or attached: a file, and a line.
pub(in crate::migration_history) type UnknownMoves = BTreeSet<(String, usize)>;

impl MovedIndexes {
    /// Where a replay met a rename or an attach of an index that no migration creates.
    pub(in crate::migration_history) fn unknown(state: &SchemaState) -> UnknownMoves {
        let statements = state.opaque_statements.iter();
        statements
            .filter(|it| it.moves_unknown_index())
            .map(|it| (it.file.clone(), it.line))
            .collect()
    }

    /// The facts of a file without the statements that keep every index.
    pub(in crate::migration_history) fn leave_out<'a>(
        file: &str,
        facts: &'a SqlSchemaFileFacts,
        unknown: &UnknownMoves,
    ) -> Cow<'a, SqlSchemaFileFacts> {
        let unread = &facts.unanalyzable_statements;
        let keeps = |it: &SqlSchemaEvent| {
            !it.beside_unread
                && (keeps_index(&it.kind)
                    || is_move(&it.kind)
                        && unknown.contains(&(file.to_owned(), it.line))
                        && alone(facts, it.line))
        };
        if !facts.schema_events.iter().any(keeps) && !unread.iter().any(sets_option) {
            return Cow::Borrowed(facts);
        }
        let mut facts = facts.clone();
        facts.schema_events.retain(|it| !keeps(it));
        facts.unanalyzable_statements.retain(|it| !sets_option(it));
        Cow::Owned(facts)
    }
}

fn is_move(event: &Kind) -> bool {
    matches!(event, Kind::RenameIndex(_) | Kind::AttachIndex(_))
}

/// With two of them on a line, nobody can tell which one the replay did not know.
fn alone(facts: &SqlSchemaFileFacts, line: usize) -> bool {
    let events = facts.schema_events.iter();
    events
        .filter(|it| it.line == line && is_move(&it.kind))
        .count()
        == 1
}

fn keeps_index(event: &Kind) -> bool {
    match event {
        Kind::RenameIndex(rename) => rename.conditional,
        Kind::AttachIndex(attach) => attach.conditional,
        // A `COMMENT ON INDEX` that may run is the one event with this shape.
        Kind::Opaque {
            target: None,
            categories,
            table_presence: OpaqueTablePresence::None,
            ..
        } => categories == &[Category::Indexes],
        _ => false,
    }
}

/// `ALTER INDEX` with an option that the parser does not read, such as `SET (fillfactor = 70)`.
fn sets_option(statement: &SqlUnanalyzableStatement) -> bool {
    let head = statement.head.to_ascii_uppercase();
    let mut words = head.split_whitespace();
    statement.valid_unsupported
        && !statement.beside_unread
        && words.next() == Some("ALTER")
        && words.next() == Some("INDEX")
        && words.any(|word| matches!(word, "SET" | "RESET"))
}
