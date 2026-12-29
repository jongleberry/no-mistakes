//! Present each unreadable migration statement once. Retain per-rule
//! severity, messages and counts even when the two channels overlap.
use super::{diagnostic_line, CheckResults, RuleFinding, SafeText};
use crate::check_runner::parse_sites::Sites;
use no_mistakes::codebase::rules::postgres_unanalyzable_schema::PARSE_DIRECTIVE;
use std::collections::BTreeMap;

type Site<'a> = (&'a str, usize, Option<&'a str>);

#[derive(Default)]
struct Group {
    labels: Vec<String>,
    blocking: bool,
    shown: bool,
}

#[derive(Default)]
pub(super) struct Groups<'a> {
    parser: Sites<'a>,
    sites: BTreeMap<Site<'a>, Group>,
    pub(super) mixed: usize,
}

impl<'a> Groups<'a> {
    pub(super) fn new(results: &'a CheckResults) -> Self {
        let mut groups = Self {
            parser: Sites::index(results.rules.iter().chain(&results.advisories)),
            ..Self::default()
        };
        for (findings, advisory) in [(&results.rules, false), (&results.advisories, true)] {
            for f in findings {
                let Some((head, prefix)) = groups.parser.get(f) else {
                    continue;
                };
                let site = (f.file.as_str(), f.line, head);
                let group = groups.sites.entry(site).or_default();
                if advisory && group.blocking {
                    groups.mixed += 1;
                }
                group.blocking |= !advisory;
                let severity = if advisory { "advisory " } else { "" };
                let label = format!("{severity}{prefix}{}", f.rule);
                if !group.labels.contains(&label) {
                    group.labels.push(label);
                }
            }
        }
        groups
    }

    /// Return true for every member of a group, printing it at the first
    /// occurrence in the original ordering.
    pub(super) fn render(&mut self, f: &'a RuleFinding) -> std::io::Result<bool> {
        let Some((head, _)) = self.parser.get(f) else {
            return Ok(false);
        };
        let group = self
            .sites
            .get_mut(&(f.file.as_str(), f.line, head))
            .expect("indexed SQL statement");
        if !group.shown {
            group.shown = true;
            let detail = head.map_or_else(String::new, |head| format!(" `{}`", SafeText(head)));
            diagnostic_line!(
                "{}:{} SQL statement{} could not be analyzed (unsupported or unparseable SQL) for {}. For an intentional statement, use `-- no-mistakes-disable-next-line {PARSE_DIRECTIVE}: reason`",
                SafeText(&f.file),
                f.line,
                detail,
                SafeText(&group.labels.join(", ")),
            );
        }
        Ok(true)
    }
}
