use crate::codebase::postgres::statements::SqlFactSite;
use crate::codebase::postgres::{SqlByteOrigins, SqlStatementFileFacts};
use crate::fx::FxHashMap;

pub(super) fn collect(
    facts: &SqlStatementFileFacts,
    parsed_sql: &str,
    original_sql: &str,
    origins: &SqlByteOrigins,
    origin_start: usize,
) -> FxHashMap<SqlFactSite, usize> {
    let mut out = FxHashMap::default();
    if origins.is_empty() {
        return out;
    }
    let Some(locations) = &facts.variant_locations else {
        return out;
    };
    let prefix = parsed_sql.len() - original_sql.len();
    let mut tokens = FxHashMap::default();
    let mut at = (1, 1);
    for (offset, character) in parsed_sql.char_indices() {
        tokens.insert(at, offset);
        at = if character == '\n' {
            (at.0 + 1, 1)
        } else {
            (at.0, at.1 + 1)
        };
    }
    for (site, position) in &locations.positions {
        if let Some(offset) = tokens
            .get(&(position.sql_line, position.sql_column))
            .and_then(|offset| offset.checked_sub(prefix))
            .and_then(|offset| origins.get(origin_start + offset))
        {
            out.insert(site.clone(), offset as usize);
        }
    }
    out
}

pub(super) struct FragmentOrigin {
    pub span: (u32, u32),
    pub sql: Box<str>,
    pub prefix_size: usize,
}

impl FragmentOrigin {
    pub(super) fn position(&self, source: &str, line: usize, column: usize) -> Option<usize> {
        let start = self.span.0 as usize;
        let raw = source.get(start..self.span.1 as usize)?;
        let mut matches = raw.match_indices(self.sql.as_ref());
        let (origin, _) = matches.next()?;
        if matches.next().is_some() {
            return None;
        }
        let mut lines = self.sql.split_inclusive('\n');
        let line_start: usize = lines
            .by_ref()
            .take(line.checked_sub(1)?)
            .map(str::len)
            .sum();
        let column_prefix = if line == 1 { self.prefix_size } else { 0 };
        let column = column.checked_sub(column_prefix + 1)?;
        let (byte, _) = lines.next()?.char_indices().nth(column)?;
        Some(start + origin + line_start + byte)
    }
}

impl super::PreparedSqlFragment {
    pub(crate) fn display_line(
        &self,
        source: Option<&str>,
        position: Option<usize>,
        line: usize,
    ) -> usize {
        source.zip(position).map_or(
            self.line.saturating_sub(1) as usize + line,
            |(source, position)| {
                crate::codebase::ts_source::byte_offset_to_line(source, position) as usize
            },
        )
    }

    pub(crate) fn fragment_source_position(
        &self,
        source: Option<&str>,
        site: SqlFactSite,
    ) -> Option<usize> {
        self.physical_sites.get(&site).copied().or_else(|| {
            let position = self.statements.variant_locations.as_ref()?.position(site)?;
            self.origin
                .as_ref()?
                .position(source?, position.sql_line, position.sql_column)
        })
    }
}
