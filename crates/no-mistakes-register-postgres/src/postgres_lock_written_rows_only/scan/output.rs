use super::{relation_matches, CompiledOptions, Mode, RuleFinding, Site, SqlFactContext, RULE_ID};
use crate::postgres::{SqlObligationVerdict, SqlVerdictStatus};
use no_mistakes_core::codebase::rules::PostgresFindings;
pub(super) struct Output<'a> {
    options: &'a CompiledOptions,
    facts: &'a dyn SqlFactContext,
    findings: PostgresFindings,
}
impl<'a> Output<'a> {
    pub fn new(options: &'a CompiledOptions, facts: &'a dyn SqlFactContext) -> Self {
        Self {
            options,
            facts,
            findings: Default::default(),
        }
    }
}
impl no_mistakes_postgres_rules::lock_written_rows_only::scan::Output for Output<'_> {
    fn write_set(&mut self, site: &Site<'_>, relation: &str) -> bool {
        self.options
            .write_sets_audit
            .as_ref()
            .expect("prepared audit")
            .usage
            .suppress(self.options.write_sets.iter().map(|entry| {
                entry.file == site.file
                    && Some(entry.transaction_line) == site.call.transaction_line
                    && entry
                        .relations
                        .iter()
                        .any(|name| relation_matches(name, relation))
            }))
    }
    fn unresolved(&mut self, site: &Site<'_>, message: &str) {
        self.options.incomplete_files.insert(site.file.into());
        let mode = self.options.unanalyzable;
        self.push(site, "unanalyzable", None, None, message, mode);
    }
    fn unresolved_sql_recovery(
        &mut self,
        site: &Site<'_>,
        span: (u32, u32),
        covered_by_ratchet: bool,
    ) {
        if self.options.delegate_sql_gaps && covered_by_ratchet {
            self.options.incomplete_files.insert(site.file.into());
        } else {
            let index = self.findings.len();
            self.unresolved(site, "executed SQL cannot be recovered completely; use static SQL so lock scope and writes can be checked");
            if let Some(row) = self.findings.0.get_mut(index) {
                crate::query_gap::recovery(self.facts, site.call, span, &mut row.finding);
            }
        }
    }
    fn mode(&self, check: &str) -> Mode {
        self.options.mode(check)
    }
    fn emit(
        &mut self,
        site: &Site<'_>,
        check: &str,
        relation: Option<&str>,
        key: Option<&str>,
        message: &str,
    ) {
        let mode = self.options.mode(check);
        self.push(site, check, relation, key, message, mode);
    }
}
impl Output<'_> {
    fn push(
        &mut self,
        site: &Site<'_>,
        check: &str,
        relation: Option<&str>,
        key: Option<&str>,
        message: &str,
        mode: Mode,
    ) {
        if mode == Mode::Ignore {
            return;
        }
        let allowed =
            self.options
                .allow_audit
                .as_ref()
                .expect("prepared audit")
                .usage
                .suppress(
                    self.options.allow.iter().map(|entry| {
                        entry.matches(site.file, site.call.line as usize, relation, key)
                    }),
                );
        if allowed {
            return;
        }
        let verb = match check {
            super::super::ANNOTATION_CLAIMS_LOCK => "runs",
            _ => "locks",
        };
        let message = site.call.lock_helper.as_deref().map_or_else(
            || message.to_owned(),
            |(name, line)| format!("{message}; helper {name} {verb} at line {line}"),
        );
        if mode == Mode::Fail {
            let line = site.call.line as usize;
            self.findings.push(finding(
                site.file,
                line,
                check,
                &format!("{check}: {message}"),
            ));
        } else {
            let start = site
                .source
                .split_inclusive('\n')
                .take(site.call.line.saturating_sub(1) as usize)
                .map(str::len)
                .sum::<usize>() as u32;
            self.facts.record_sql_advisory(SqlObligationVerdict {
                profile: self.options.embedded.clone(),
                rule: RULE_ID.into(),
                application: None,
                subcheck: check.into(),
                file: site.file.into(),
                span: (start, start),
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
            });
        }
    }
    pub fn into_findings(self) -> PostgresFindings {
        self.findings
    }
    pub fn extend(&mut self, findings: PostgresFindings) {
        self.findings.extend(findings);
    }
    fn complete(&self, file: Option<&str>) -> bool {
        file.map_or_else(
            || !self.options.checked_files.is_empty() && self.options.incomplete_files.is_empty(),
            |file| {
                self.options.checked_files.contains(file)
                    && !self.options.incomplete_files.contains(file)
            },
        )
    }
    pub fn finish(mut self) -> PostgresFindings {
        self.findings.extend(
            self.options
                .allow_audit
                .as_ref()
                .expect("prepared audit")
                .finish(
                    |index| self.complete(self.options.allow[index].file.as_deref()),
                    |index| format!("allow[{}]", index + 1),
                ),
        );
        self.findings.extend(
            self.options
                .write_sets_audit
                .as_ref()
                .expect("prepared audit")
                .finish(
                    |index| self.complete(Some(&self.options.write_sets[index].file)),
                    |index| {
                        format!(
                            "{}:{}",
                            self.options.write_sets[index].file,
                            self.options.write_sets[index].transaction_line
                        )
                    },
                ),
        );
        self.findings
    }
}
fn finding(file: &str, line: usize, target: &str, message: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.into(),
        file: file.into(),
        line,
        message: format!("{file}:{line}: {message}"),
        import: None,
        target: Some(target.into()),
    }
}
