//! Match only surviving diagnostics. Several rules deduplicate identical
//! messages on a line, so a single visible row can cover multiple calls.
use super::{diagnostic_line, CheckResults, RuleFinding, SafeText};
use crate::codebase::check_facts::QueryGap;
use crate::codebase::postgres::SqlResidualReason;
use std::collections::{BTreeMap, BTreeSet};

type Site<'a> = (&'a str, (u32, u32));

#[derive(Default)]
struct Group<'a> {
    blocking: BTreeSet<String>,
    advising: BTreeSet<String>,
    reasons: BTreeSet<SqlResidualReason>,
    members: BTreeSet<&'a RuleFinding>,
    context: BTreeSet<&'a str>,
    line: usize,
    show_span: bool,
}

#[derive(Default)]
pub(super) struct Groups<'a> {
    sites: BTreeMap<Site<'a>, Group<'a>>,
    grouped: BTreeSet<&'a RuleFinding>,
}

impl<'a> Groups<'a> {
    pub(super) fn new(results: &'a CheckResults) -> Self {
        let mut groups = Self::default();
        if results.query_gaps.is_empty() {
            return groups;
        }
        let key = |f: &'a RuleFinding| (f.file.as_str(), f.line, f.rule.as_str(), &f.target);
        let mut evidence = BTreeMap::new();
        for gap in &results.query_gaps {
            evidence
                .entry(key(&gap.finding))
                .or_insert_with(Vec::new)
                .push(gap);
        }
        let mut lines = BTreeMap::new();
        for (rows, blocking) in [(&results.rules, true), (&results.advisories, false)] {
            for row in rows {
                let Some(gaps) = evidence.get(&key(row)) else {
                    continue;
                };
                for gap in gaps {
                    let Some(prefix) = row.message.strip_suffix(&gap.finding.message) else {
                        continue;
                    };
                    if !gap.application.matches(blocking, prefix) {
                        continue;
                    }
                    let group = groups.sites.entry((&row.file, gap.span)).or_default();
                    group.add(row, gap, prefix, blocking);
                    lines
                        .entry((row.file.as_str(), row.line))
                        .or_insert_with(BTreeSet::new)
                        .insert(gap.span);
                }
            }
        }
        // A report with no shared sites keeps the usual repeated-message preview.
        if groups
            .sites
            .values()
            .all(|group| group.blocking.len() + group.advising.len() == 1)
            && lines.values().all(|spans| spans.len() == 1)
        {
            return Self::default();
        }
        for (&(file, _), group) in &mut groups.sites {
            group.show_span = lines[&(file, group.line)].len() > 1;
            groups.grouped.extend(&group.members);
        }
        groups
    }

    pub(super) fn count(&self, rows: &[RuleFinding], blocking: bool) -> usize {
        let ungrouped = rows.iter().filter(|row| !self.contains(row)).count();
        ungrouped
            + self
                .sites
                .values()
                .filter(|group| group.blocking.is_empty() != blocking)
                .count()
    }

    pub(super) fn contains(&self, row: &RuleFinding) -> bool {
        self.grouped.contains(row)
    }

    pub(super) fn print(&self, blocking: bool) -> std::io::Result<()> {
        for ((file, span), group) in &self.sites {
            if group.blocking.is_empty() == blocking {
                continue;
            }
            let severity = if blocking { "" } else { "advisory " };
            let labels = group.labels();
            let detail = if group.show_span {
                format!(" (bytes {}..{})", span.0, span.1)
            } else {
                String::new()
            };
            // A test SQL excerpt already ends in its call span. When the
            // location disambiguates calls on one line, print that span once.
            let context = group
                .context
                .iter()
                .map(|part| part.strip_suffix(&detail).unwrap_or(part))
                .collect::<String>();
            diagnostic_line!(
                "{severity}{}:{}{detail} {}{}. Affected rules: {}",
                SafeText(file),
                group.line,
                group.cause(),
                SafeText(&context),
                SafeText(&labels)
            );
        }
        Ok(())
    }
}

impl<'a> Group<'a> {
    fn add(&mut self, row: &'a RuleFinding, gap: &'a QueryGap, prefix: &str, blocking: bool) {
        self.line = row.line;
        self.members.insert(row);
        self.reasons.insert(gap.reason);
        self.context.extend(gap.context.iter().map(String::as_str));
        let labels = if blocking {
            &mut self.blocking
        } else {
            &mut self.advising
        };
        let prefix = gap.application.prefix.as_deref().unwrap_or(prefix);
        labels.insert(format!("{prefix}{}{}", gap.application.label, row.rule));
    }

    fn labels(&self) -> String {
        let advisory = if self.blocking.is_empty() {
            ""
        } else {
            "advisory "
        };
        self.blocking
            .iter()
            .cloned()
            .chain(self.advising.iter().map(|rule| format!("{advisory}{rule}")))
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn cause(&self) -> &'static str {
        if self
            .reasons
            .contains(&SqlResidualReason::SqlVariantsTruncated)
        {
            "SQL alternatives exceeded the analysis limit. Simplify the conditional SQL"
        } else if self.reasons.contains(&SqlResidualReason::InvalidSql) {
            "The SQL could not be parsed. Check the statement syntax"
        } else {
            "The executor SQL could not be resolved. Pass a SQL literal"
        }
    }
}
