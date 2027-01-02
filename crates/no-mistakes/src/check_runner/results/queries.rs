//! Project surviving, individually accounted rule decisions onto executor calls.
use super::model::QueryGroup;
use super::{CheckResults, RuleFinding};
use crate::codebase::check_facts::{QueryApplication, QueryGap};
use crate::codebase::postgres::SqlResidualReason;
use crate::config::v2::NoMistakesConfig;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
struct Group<'a> {
    rules: BTreeSet<&'a str>,
    labels: BTreeSet<String>,
    context: BTreeSet<&'a str>,
    members: BTreeSet<usize>,
    low: bool,
}

type Site<'a> = (&'a str, usize, (u32, u32), SqlResidualReason);
type Key<'a> = (&'a str, usize, &'a str, Option<&'a str>, &'static str);

impl CheckResults {
    /// Run after suppression, severity routing, baseline accounting and custom messages.
    pub(super) fn group_queries(&mut self, config: &NoMistakesConfig) {
        let gaps = std::mem::take(&mut self.query_gaps.pending);
        if gaps.is_empty() {
            return;
        }
        let mut evidence = BTreeMap::new();
        for gap in &gaps {
            let key: Key = (
                &gap.file,
                gap.line,
                &gap.rule,
                gap.target.as_deref(),
                gap.reason.code(),
            );
            evidence.entry(key).or_insert_with(Vec::new).push(gap);
        }
        let mut lines = BTreeMap::new();
        let mut groups = BTreeMap::new();
        for (blocking, rows) in [(true, &mut self.rules), (false, &mut self.advisories)] {
            for (index, row) in rows.iter_mut().enumerate() {
                let [cause] = row.causes.as_slice() else {
                    continue;
                };
                let key: Key = (
                    &row.file,
                    row.line,
                    &row.rule,
                    row.target.as_deref(),
                    cause.kind,
                );
                let Some(matches) = evidence.get(&key) else {
                    continue;
                };
                row.causes.clear();
                for gap in matches {
                    if !gap.application.channel.matches(blocking, &gap.rule, config) {
                        continue;
                    }
                    lines
                        .entry((gap.file.as_str(), gap.line))
                        .or_insert_with(BTreeSet::new)
                        .insert(gap.span);
                    let site: Site = (&gap.file, gap.line, gap.span, gap.reason);
                    let group = groups
                        .entry((blocking, site))
                        .or_insert_with(Group::default);
                    group.add(gap, config, index);
                }
            }
        }
        for (blocking, rows) in [(true, &mut self.rules), (false, &mut self.advisories)] {
            let metadata = if blocking {
                &mut self.query_gaps.blocking
            } else {
                &mut self.query_gaps.advising
            };
            let mut grouped = BTreeSet::new();
            let mut output = Vec::new();
            for (&(channel, site), group) in &groups {
                if channel != blocking {
                    continue;
                }
                let show_span = lines[&(site.0, site.1)].len() > 1;
                if !show_span
                    && group.labels.len() == 1
                    && group.members.len() == 1
                    && !groups.contains_key(&(!channel, site))
                {
                    continue;
                }
                grouped.extend(group.members.iter().copied());
                let (row, query) = group.row(site, show_span);
                output.push(row);
                metadata.push(query);
            }
            if !grouped.is_empty() {
                output.extend(
                    std::mem::take(rows)
                        .into_iter()
                        .enumerate()
                        .filter_map(|(index, row)| (!grouped.contains(&index)).then_some(row)),
                );
                *rows = output;
            }
        }
    }
}

impl<'a> Group<'a> {
    fn add(&mut self, gap: &'a QueryGap, config: &NoMistakesConfig, index: usize) {
        self.members.insert(index);
        self.rules.insert(&gap.rule);
        self.context.extend(gap.context.iter().map(String::as_str));
        let applications = config.rule_applications(&gap.rule);
        let rule = applications.get(gap.application.index);
        self.low |= rule.is_some_and(|rule| {
            config
                .effective_rule_analysis(rule)
                .is_ok_and(|analysis| analysis.effort == crate::config::v2::Effort::Low)
        });
        let label = if gap.application.label.is_empty() {
            rule.map_or_else(
                || gap.rule.clone(),
                |rule| {
                    let prefix = QueryApplication::label(
                        gap.application.index,
                        rule.name.as_deref(),
                        applications.len() > 1,
                    );
                    rule.with_message(format!("{prefix}{}", gap.rule))
                },
            )
        } else {
            format!("{}{}", gap.application.label, gap.rule)
        };
        self.labels.insert(label);
    }

    fn row(
        &self,
        (file, line, span, reason): Site<'_>,
        show_span: bool,
    ) -> (RuleFinding, QueryGroup) {
        let cause = match reason {
            SqlResidualReason::SqlVariantsTruncated => {
                "SQL alternatives exceeded the analysis limit. Simplify the conditional SQL"
            }
            SqlResidualReason::InvalidSql => {
                "The SQL could not be parsed. Check the statement syntax"
            }
            _ => "The executor SQL could not be resolved. Pass a SQL literal",
        };
        let detail = if show_span {
            format!(" (bytes {}..{})", span.0, span.1)
        } else {
            String::new()
        };
        // A test SQL excerpt already ends in its call span. When the
        // location disambiguates calls on one line, print that span once.
        let mut context = self
            .context
            .iter()
            .map(|part| part.strip_suffix(&detail).unwrap_or(part))
            .collect::<String>();
        if self.low {
            context.push_str("; ");
            context.push_str(crate::codebase::check_facts::LOW_SQL_REWRITE);
        }
        let labels = self
            .labels
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        (
            RuleFinding {
                rule: self.rules.first().unwrap().to_string(),
                file: file.into(),
                line,
                message: format!(
                    "{file}:{line}{detail} {cause}{context}. Affected rules: {labels}"
                ),
                target: None,
                import: None,
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
            },
            QueryGroup {
                affected_rules: self.rules.iter().map(|rule| rule.to_string()).collect(),
                query_span: span,
                query_cause: reason.code(),
            },
        )
    }
}
