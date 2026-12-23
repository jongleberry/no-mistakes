//! `.append` chains, recovered by the walk that reads executed SQL.
use super::units::Chain;
use crate::embedded::walk::composed_builders::ComposedBuilder;
use crate::embedded::{extract_embedded_sql_from_program, EmbeddedSqlOptions, TrustedSqlTag};
use no_mistakes_postgres_sql::template_relations::sql_statement_relations;
use oxc_ast::ast::Program;
use std::path::Path;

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
    facts.composed_builders.iter().filter_map(chain).collect()
}

/// The source line of a position in the composed text.
fn source_line(builder: &ComposedBuilder, line: u32, column: u32) -> u32 {
    let position = builder
        .positions
        .iter()
        .rev()
        .find(|position| (position.sql_line, position.sql_column) <= (line, column));
    position.map_or(builder.line + line - 1, |position| {
        position.source_line + line - position.sql_line
    })
}

fn chain(builder: &ComposedBuilder) -> Option<Chain> {
    let found = sql_statement_relations(&builder.sql_text)?;
    let rows = 1..=builder.sql_text.lines().count() as u32;
    let lines = rows
        .map(|line| source_line(builder, line, 1))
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
        .map(|relation| {
            (
                source_line(builder, relation.line, relation.column),
                relation,
            )
        })
        .collect();
    let qualifiers = found
        .qualifiers
        .into_iter()
        .map(|(qualifier, line, column)| (source_line(builder, line, column), qualifier))
        .collect();
    let dynamic_lines = found
        .dynamic_names
        .into_iter()
        .map(|(line, column)| source_line(builder, line, column))
        .collect();
    Some(Chain {
        sql: builder.sql_text.clone(),
        lines,
        relations,
        line: builder.line,
        qualifiers,
        dynamic_lines,
        unread_statement: found.unread_statement,
    })
}
