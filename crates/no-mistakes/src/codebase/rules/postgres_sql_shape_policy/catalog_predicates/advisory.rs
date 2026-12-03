use super::{
    locations::CatalogSite, non_row_type, CatalogTable, Checks, RULE_ID, VACUOUS_NOT_NULL_OR,
};
use crate::codebase::postgres::{SqlObligationVerdict, SqlVerdictStatus};
use crate::codebase::ts_source::relative_slash_path;
use no_mistakes_rule_kernel::source_access::read_language_source;

impl Checks<'_> {
    pub(super) fn advise_not_null_or(
        &self,
        file: &str,
        source: Option<&str>,
        location: &CatalogSite<'_>,
        table: &CatalogTable,
        columns: &[String],
    ) {
        for column in columns {
            let Some(entry) = table.columns.iter().find(|entry| entry.name == *column) else {
                self.advise(
                    file,
                    source,
                    location,
                    VACUOUS_NOT_NULL_OR,
                    SqlVerdictStatus::Abstain,
                    format!(
                        "Could not resolve column {}.{column} in the schema catalog.",
                        table.name
                    ),
                );
                continue;
            };
            if entry.nullable {
                continue;
            }
            let (status, message) = if non_row_type(&entry.data_type) {
                (
                    SqlVerdictStatus::Violation,
                    format!(
                        "{}.{column} is NOT NULL. Remove its IS NULL arm from the OR predicate.",
                        table.name,
                    ),
                )
            } else {
                (SqlVerdictStatus::Abstain, format!(
                    "Could not verify scalar or array null semantics for {}.{column} of catalog type {}.",
                    table.name, entry.data_type,
                ))
            };
            self.advise(file, source, location, VACUOUS_NOT_NULL_OR, status, message);
        }
    }

    pub(super) fn advise(
        &self,
        file: &str,
        source: Option<&str>,
        location: &CatalogSite<'_>,
        subcheck: &str,
        status: SqlVerdictStatus,
        message: String,
    ) {
        let Some(source) = source else {
            return;
        };
        let owner_file = file;
        let owner_line = location.owner_directive_line(source);
        let physical_source = location
            .advisory_path
            .filter(|_| owner_line.is_none())
            .and_then(|path| {
                read_language_source(self.sources, path)
                    .map(|source| (relative_slash_path(self.root, path), source))
            });
        let (file, source) = physical_source
            .as_ref()
            .map_or((file, source), |(file, source)| {
                (file.as_str(), source.as_ref())
            });
        let line = owner_line.unwrap_or_else(|| location.line());
        let mut starts =
            std::iter::once(0).chain(source.match_indices('\n').map(|(offset, _)| offset + 1));
        let start = starts.nth(line.saturating_sub(1)).unwrap_or(source.len());
        let end = starts.next().unwrap_or(source.len());
        let span = self
            .ratchet_offset(file, location, source, start..end, owner_line.is_some())
            .map_or((start, end), |offset| (offset, offset + 1));
        let advisory = SqlObligationVerdict {
            profile: self.opts.embedded.clone(),
            rule: RULE_ID.into(),
            application: None,
            subcheck: subcheck.into(),
            file: file.into(),
            span: (span.0 as u32, span.1 as u32),
            status,
            advisory: true,
            evidence: None,
            known_prefix: None,
            helper_lines: Vec::new(),
            residual_reasons: vec![message],
        };
        self.record_advisory_origin(owner_file, location, &advisory);
        self.facts.record_sql_advisory(advisory);
    }

    fn ratchet_offset(
        &self,
        file: &str,
        site: &CatalogSite<'_>,
        source: &str,
        line: std::ops::Range<usize>,
        on_owner: bool,
    ) -> Option<usize> {
        let prepared = self.facts.prepared();
        prepared.baseline_sql_gaps.as_ref()?;
        if let Some((_, column)) = site.native_position.filter(|_| file.ends_with(".sql")) {
            return source[line.clone()].char_indices().nth(column.saturating_sub(1))
                .map(|(offset, _)| line.start + offset);
        }
        if !on_owner || site.advisory_path.is_none() {
            if let Some(offset) = site.advisory_offset.filter(|offset| line.contains(offset)) {
                return Some(offset);
            }
        }
        let file = prepared.embedded_sql(&self.root.join(file), &self.opts.embedded).ok()?;
        let &(start, end) = file.call_spans.get(site.call_index?)?;
        let offset = line.start.max(start as usize);
        (offset < line.end.min(end as usize)).then_some(offset)
    }

    fn record_advisory_origin(
        &self,
        owner_file: &str,
        site: &CatalogSite<'_>,
        advisory: &SqlObligationVerdict,
    ) {
        let facts = self.facts.prepared();
        if facts.baseline_sql_gaps.is_none() {
            return;
        }
        let owner = self.root.join(owner_file);
        if let Some(position) = site.native_position.filter(|_| owner_file.ends_with(".sql")) {
            if let Some(digest) = facts.baseline_native_statement(&owner, position) {
                facts.record_baseline_advisory(advisory, digest);
            }
            return;
        }
        let Some(index) = site.call_index else {
            return;
        };
        let Ok(embedded) = self.facts.embedded_sql(&owner, &advisory.profile) else {
            return;
        };
        if let Some((&span, call)) = embedded.call_spans.get(index).zip(embedded.calls.get(index)) {
            if let Some(digest) = crate::codebase::postgres::ratchet::call_digest(
                &owner, facts, span, Some((span, call)), None,
            ) {
                if owner_file == advisory.file {
                    facts.record_baseline_advisory(advisory, digest);
                } else {
                    facts.record_baseline_advisory_owner(advisory, (owner, span), digest);
                }
            }
        }
    }
}
