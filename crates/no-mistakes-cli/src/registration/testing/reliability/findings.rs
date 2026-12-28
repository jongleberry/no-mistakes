use super::unread::{unreadable, Unread};
use super::{Allowlist, ExceptionAudit, Inputs, Location, SourceDemand};
use anyhow::Result;
use no_mistakes_core::codebase::check_outcome::CheckInputFailure;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_ts_facts::fx::FxHashSet;
use std::path::Path;

mod location;

pub(super) struct RuleContext<'a> {
    pub(super) id: &'a str,
    pub(super) max_retries: u64,
    pub(super) allowlist: &'a Allowlist,
    pub(super) audit: &'a ExceptionAudit,
    pub(super) fixtures: &'a FxHashSet<(String, String)>,
    pub(super) unread: Unread<'a>,
}

impl RuleContext<'_> {
    pub(super) fn suppress(&self, relative: &str, project: Option<&str>) -> bool {
        self.audit.audit.usage.suppress(
            self.allowlist
                .selectors
                .iter()
                .map(|entry| entry.matches(relative, project)),
        )
    }

    pub(super) fn suppress_path(&self, relative: &str) -> bool {
        self.audit
            .audit
            .usage
            .suppress(self.allowlist.selectors.iter().map(|entry| match entry {
                super::options::Selector::Path(pattern) => pattern.is_match(relative),
                super::options::Selector::Project(_) => false,
            }))
    }
    fn record_unread(&self, relative: &str, location: &Location, out: &mut AnalysisDiagnostics) {
        if !self.suppress(relative, location.project.as_deref()) {
            if let Some(finding) = self.unread.finding(relative, location, self.max_retries) {
                out.unanalyzable(self.unread.policy, finding);
            }
        }
    }
    /// Whether the allowlist names the file or the project of `location`.
    fn allows(&self, relative: &str, location: &Location) -> bool {
        let mut project = location.project.iter();
        self.allowlist.paths.is_match(relative)
            || project.any(|name| self.allowlist.projects.contains(name))
    }
    pub(super) fn finding(
        &self,
        relative: &str,
        location: &Location,
        target: &str,
        message: String,
    ) -> RuleFinding {
        RuleFinding {
            rule: self.id.into(),
            file: relative.into(),
            line: location.line,
            message,
            import: None,
            target: Some(target.into()),
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        }
    }

    /// Whether `options.fixtures` names the export that `location` calls.
    fn configures(&self, location: &Location) -> bool {
        let mut exports = location.resolved_playwright_exports.iter();
        exports.any(|(m, e)| self.fixtures.contains(&(m.clone(), e.to_string())))
    }
}

pub(super) fn source_findings(
    path: &Path,
    relative: &str,
    inputs: &Inputs<'_>,
    ctx: &RuleContext<'_>,
    demand: SourceDemand,
) -> Result<AnalysisDiagnostics> {
    let id = ctx.id;
    let Some(facts) = inputs.facts.and_then(|facts| facts.ts.get(path)) else {
        anyhow::bail!("{id}: missing prepared facts for {relative}");
    };
    if let Some(message) = &facts.parse_error {
        return unreadable(inputs, path, relative, id, message.clone()).map(|findings| {
            AnalysisDiagnostics {
                findings,
                ..Default::default()
            }
        });
    }
    let mut state = location::ScanState::default();
    for entry in facts
        .test_reliability
        .iter()
        .filter(|entry| entry.factory.is_none() && demand.includes(entry.origin))
    {
        location::inspect_location(path, relative, inputs, ctx, entry, &mut state);
    }
    if let Some(message) = state.first_unresolved {
        return Err(CheckInputFailure::source(relative, message).into());
    }
    if state.complete {
        ctx.audit.checked(path);
    }
    Ok(state.out)
}
