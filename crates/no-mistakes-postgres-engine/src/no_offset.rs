//! OFFSET sites in prepared statement order, including nested queries.
use crate::statements::{SqlFactSite, SqlStatementFileFacts};
use no_mistakes_postgres_sql::SqlOffsetFact;

/// Keep variants in the order used by the prepared statement projection.
pub fn calls(
    file: Option<&crate::EmbeddedSqlFileFacts>,
) -> impl Iterator<
    Item = (
        &crate::EmbeddedSqlFileFacts,
        usize,
        std::borrow::Cow<'_, crate::EmbeddedSqlCall>,
    ),
> + Clone {
    file.into_iter().flat_map(|file| {
        file.calls
            .iter()
            .enumerate()
            .flat_map(move |(index, call)| {
                call.statement_calls()
                    .map(move |branch| (file, index, branch))
            })
    })
}

pub fn sites(
    statement: &SqlStatementFileFacts,
) -> impl Iterator<Item = (SqlFactSite, SqlOffsetFact)> + '_ {
    statement
        .offset_uses
        .iter()
        .copied()
        .enumerate()
        .map(|(index, fact)| (SqlFactSite::Offset(index), fact))
}

pub fn source_offset(statement: &SqlStatementFileFacts, site: &SqlFactSite) -> Option<usize> {
    statement
        .variant_locations
        .as_ref()?
        .position(site.clone())?
        .source_offset
}

#[cfg(test)]
mod tests;
