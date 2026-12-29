use super::{
    locations::CatalogSite, non_row_type, CatalogTable, Checks, RULE_ID, VACUOUS_NOT_NULL_OR,
};
use no_mistakes_core::codebase::postgres::{SqlObligationVerdict, SqlVerdictStatus};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_rule_kernel::source_access::read_language_source;

pub(super) struct ShapeAdvice<'a> {
    pub(super) subcheck: &'a str,
    pub(super) status: SqlVerdictStatus,
    pub(super) subject: String,
    pub(super) message: String,
}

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
            let subject = format!("column:{}.{column}", table.name);
            let Some(entry) = table.columns.iter().find(|entry| entry.name == *column) else {
                self.advise(
                    file,
                    source,
                    location,
                    ShapeAdvice {
                        subcheck: VACUOUS_NOT_NULL_OR,
                        status: SqlVerdictStatus::Abstain,
                        subject,
                        message: format!(
                            "Could not resolve column {}.{column} in the schema catalog.",
                            table.name
                        ),
                    },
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
            self.advise(
                file,
                source,
                location,
                ShapeAdvice {
                    subcheck: VACUOUS_NOT_NULL_OR,
                    status,
                    subject,
                    message,
                },
            );
        }
    }

    pub(super) fn advise(
        &self,
        file: &str,
        source: Option<&str>,
        location: &CatalogSite<'_>,
        advice: ShapeAdvice<'_>,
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
        let advisory = SqlObligationVerdict {
            profile: self.opts.embedded.clone(),
            rule: RULE_ID.into(),
            application: None,
            subcheck: advice.subcheck.into(),
            file: file.into(),
            span: (start as u32, end as u32),
            status: advice.status,
            advisory: true,
            evidence: None,
            known_prefix: None,
            helper_lines: Vec::new(),
            residual_reasons: vec![advice.message],
        };
        self.record_advisory_origin(owner_file, location, &advisory, &advice.subject);
        self.facts.record_sql_advisory(advisory);
    }

    fn record_advisory_origin(
        &self,
        owner_file: &str,
        site: &CatalogSite<'_>,
        advisory: &SqlObligationVerdict,
        subject: &str,
    ) {
        let facts = self.facts.prepared();
        if facts.baseline_sql_gaps.is_none() {
            return;
        }
        let with_subject =
            |digest: &str| no_mistakes_rule_kernel::check_ratchet::fingerprint([digest, subject]);
        let owner = self.root.join(owner_file);
        if let Some(position) = site
            .native_position
            .filter(|_| owner_file.ends_with(".sql"))
        {
            if let Some(digest) = facts.baseline_native_statement(&owner, position) {
                let pos = (position.0 as u32, position.1 as u32);
                facts.record_baseline_advisory_owner(
                    advisory,
                    (owner, pos, None),
                    with_subject(&digest),
                    Some(digest),
                );
            }
            return;
        }
        if let Some(index) = site.call_index {
            if let Some((&span, call)) = self
                .facts
                .embedded_sql(&owner, &advisory.profile)
                .ok()
                .and_then(|embedded| {
                    embedded
                        .call_spans
                        .get(index)
                        .zip(embedded.calls.get(index))
                })
            {
                if let Some(digest) = no_mistakes_core::codebase::postgres::ratchet::call_digest(
                    &owner,
                    facts,
                    span,
                    Some((span, call)),
                    None,
                ) {
                    let offset = site.advisory_offset.map(|offset| offset as u32);
                    facts.record_baseline_advisory_owner(
                        advisory,
                        (owner, span, offset),
                        with_subject(&digest),
                        Some(digest),
                    );
                }
            }
            return;
        }
        if let (Some(offset), Some(sql)) = (
            site.advisory_offset.map(|offset| offset as u32),
            site.fragment_sql,
        ) {
            let base = no_mistakes_core::codebase::postgres::ratchet::sql_fingerprint(sql);
            let span = (offset, offset.saturating_add(1));
            facts.record_baseline_advisory_owner(
                advisory,
                (owner, span, Some(offset)),
                with_subject(&base),
                None,
            );
        }
    }
}
