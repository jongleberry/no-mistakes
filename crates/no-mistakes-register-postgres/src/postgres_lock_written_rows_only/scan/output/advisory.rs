use super::{Output, Site, SqlObligationVerdict, SqlVerdictStatus, RULE_ID};

impl Output<'_> {
    pub(super) fn advise(
        &self,
        site: &Site<'_>,
        check: &str,
        message: String,
        recovery: Option<(u32, u32)>,
    ) {
        // Only SQL recovery carries an executor span. Other checks still belong to the line.
        let span = recovery.unwrap_or_else(|| {
            let start = site
                .source
                .split_inclusive('\n')
                .take(site.call.line.saturating_sub(1) as usize)
                .map(str::len)
                .sum::<usize>() as u32;
            (start, start)
        });
        let advisory = SqlObligationVerdict {
            profile: self.options.embedded.clone(),
            rule: RULE_ID.into(),
            application: None,
            subcheck: check.into(),
            file: site.file.into(),
            span,
            status: if check == "unanalyzable" {
                SqlVerdictStatus::Abstain
            } else {
                SqlVerdictStatus::Violation
            },
            advisory: true,
            evidence: None,
            known_prefix: None,
            helper_lines: vec![],
            residual_reasons: vec![message],
        };
        if recovery.is_some() {
            self.facts.prepared().record_prose_gap(
                &advisory,
                self.facts.application_index().unwrap_or_default(),
                crate::query_gap::recovery_reason(site.call),
            );
        }
        self.facts.record_sql_advisory(advisory);
    }
}
