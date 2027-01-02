use super::{SqlFactSite, SqlStatementFileFacts};

impl SqlStatementFileFacts {
    /// Failure occurrences with a compatibility fallback for older/manual projections.
    pub fn parse_failure_sites(&self) -> impl Iterator<Item = (SqlFactSite, usize)> + '_ {
        self.parse_failures
            .iter()
            .enumerate()
            .filter(|_| self.parse_failed)
            .map(|(index, failure)| (SqlFactSite::ParseFailure(index), failure.line.max(1)))
            .chain(
                (self.parse_failed && self.parse_failures.is_empty())
                    .then_some((SqlFactSite::Origin, self.origin_line.max(1))),
            )
    }

    /// Site, line and possible column write for each undecidable `EXPLAIN`.
    pub fn unknown_explain_sites(&self) -> impl Iterator<Item = (SqlFactSite, usize, bool)> + '_ {
        self.parse_failures
            .iter()
            .enumerate()
            .filter_map(|(index, failure)| {
                let may_write = failure.unknown_explain_may_write?;
                Some((
                    SqlFactSite::ParseFailure(index),
                    failure.line.max(1),
                    may_write,
                ))
            })
    }
}
