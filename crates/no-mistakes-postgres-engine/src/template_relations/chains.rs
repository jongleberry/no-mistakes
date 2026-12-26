//! `.append` chains, recovered by the walk that reads executed SQL.
use super::units::Chain;
use crate::embedded::helpers::sentinel;
use crate::embedded::walk::composed_builders::ComposedBuilder;
use crate::embedded::{
    extract_embedded_sql_from_program, EmbeddedSqlOptions, EmbeddedSqlSourcePosition, TrustedSqlTag,
};
use no_mistakes_postgres_sql::template_relations::{
    sql_partial_relations, sql_statement_relations, SqlTemplateRelations, UNREAD_PART,
};
use oxc_ast::ast::Program;
use std::collections::HashMap;
use std::path::Path;

/// How many texts of one builder are tried, the longest first, before its
/// templates are left to be read alone.
const MAX_TRIES: u32 = 4;

pub(super) fn collect(
    path: &Path,
    program: &Program<'_>,
    source: &str,
    tags: &[TrustedSqlTag],
) -> Vec<Chain> {
    // Only a file that appends can hold a chain.
    if !source.contains("append") {
        return Vec::new();
    }
    let mut options = EmbeddedSqlOptions::default().with_trusted_sql_tags(tags);
    options.track_composed_builders = true;
    let facts = extract_embedded_sql_from_program(path, program, source, &options);
    from_builders(&facts.composed_builders)
}

pub(super) fn from_builders(composed_builders: &[ComposedBuilder]) -> Vec<Chain> {
    // The mark of an imported name reads as a name, and a text that parses with
    // it is whole. Relations are read with a gap there, which ends the name
    // before it. Every other gap leaves the text partial.
    let builders: Vec<_> = composed_builders
        .iter()
        .map(|builder| {
            let (sql_text, positions, _) = widen_sql(&builder.sql_text, &builder.positions);
            let partial = builder.partial
                || builder.sql_text.contains(UNREAD_PART)
                || sql_statement_relations(&builder.sql_text).is_none();
            let mut widened = builder.clone();
            widened.sql_text = sql_text;
            widened.positions = positions;
            (widened, partial)
        })
        .collect();
    let mut chains: Vec<Chain> = (builders.iter())
        .filter(|(_, partial)| !partial)
        .filter_map(|(builder, _)| {
            let found = sql_statement_relations(&builder.sql_text)?;
            Some(chain(builder, found, false))
        })
        .collect();
    // A builder is kept after each append, so the longest text that is read
    // says all that the texts it starts with do.
    // The text of a block has tries of its own, and takes none from the rest.
    let mut unread: HashMap<(u32, Option<u32>), u32> = HashMap::new();
    for (builder, _) in builders.iter().rev() {
        let known = (chains.iter())
            .any(|chain| chain.line == builder.line && chain.sql.starts_with(&builder.sql_text));
        let block = builder.chain.filter(|_| builder.partial);
        let tries = unread.entry((builder.line, block)).or_default();
        if known || *tries == MAX_TRIES {
            continue;
        }
        match sql_partial_relations(&builder.sql_text) {
            Some(found) => chains.push(chain(builder, found, true)),
            None => *tries += 1,
        }
    }
    chains
}

/// The walk leaves a short mark for an imported constant or helper. Here it is
/// one more unread part, and what follows it on its line moves along.
pub(super) fn widen_sql(
    sql: &str,
    positions: &[EmbeddedSqlSourcePosition],
) -> (String, Vec<EmbeddedSqlSourcePosition>, bool) {
    let mut sql_text = sql.to_string();
    let mut positions = positions.to_vec();
    let mut had_sentinel = false;
    while let Some((mark, _)) = sentinel::find_all(&sql_text).into_iter().next() {
        had_sentinel = true;
        let before = &sql_text[..mark.start];
        let line = before.matches('\n').count() as u32 + 1;
        let column = before.chars().rev().take_while(|c| *c != '\n').count() as u32 + 1;
        let width = |text: &str| text.chars().count() as u32;
        let added = width(UNREAD_PART) - width(&sql_text[mark.clone()]);
        for position in &mut positions {
            if position.sql_line == line && position.sql_column > column {
                position.sql_column += added;
            }
        }
        sql_text.replace_range(mark, UNREAD_PART);
    }
    (sql_text, positions, had_sentinel)
}

/// The source line of a position in a composed or extracted SQL text.
pub(super) fn source_line(
    positions: &[EmbeddedSqlSourcePosition],
    fallback_line: u32,
    line: u32,
    column: u32,
) -> u32 {
    let position = positions
        .iter()
        .rev()
        .find(|position| (position.sql_line, position.sql_column) <= (line, column));
    position.map_or(fallback_line + line - 1, |position| {
        position.source_line + line - position.sql_line
    })
}

fn chain(builder: &ComposedBuilder, found: SqlTemplateRelations, partial: bool) -> Chain {
    let line_of = |line, column| source_line(&builder.positions, builder.line, line, column);
    let rows = 1..=builder.sql_text.lines().count() as u32;
    let lines = rows
        .map(|line| line_of(line, 1))
        .chain(
            builder
                .positions
                .iter()
                .map(|position| position.source_line),
        )
        .chain([builder.line])
        .collect();
    let relations = found
        .relations
        .into_iter()
        .map(|relation| (line_of(relation.line, relation.column), relation))
        .collect();
    let dynamic_lines = (found.dynamic_names.into_iter())
        .chain(found.stand_ins)
        .filter(|_| !partial)
        .map(|(line, column)| line_of(line, column))
        .collect();
    let qualifiers = found
        .qualifiers
        .into_iter()
        .map(|(qualifier, line, column)| (line_of(line, column), qualifier))
        .collect();
    Chain {
        sql: builder.sql_text.clone(),
        lines,
        relations,
        line: builder.line,
        qualifiers,
        dynamic_lines,
        unread_statement: found.unread_statement && !partial,
        partial,
    }
}
