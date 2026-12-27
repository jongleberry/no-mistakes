use super::unread::Unread;
use super::{Allowlist, Inputs, Location, Shape, SourceDemand, TEST_NO_RETRIES};
use crate::codebase::check_outcome::{CheckFailure, CheckInputFailure};
use crate::codebase::ts_source::has_disable_file_comment;
use crate::fx::FxHashSet;
use anyhow::Result;
use no_mistakes_rule_kernel::{finding::RuleFinding, source_access::reread_source};
use no_mistakes_rules_testing::test_reliability::{finding_details, unresolved_binding_message};
use std::path::{Path, PathBuf};

pub(super) struct RuleContext<'a> {
    pub(super) id: &'a str,
    pub(super) max_retries: u64,
    pub(super) allowlist: &'a Allowlist,
    pub(super) audit: &'a super::super::allow_audit::ExceptionAudit,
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
        self.audit.audit.usage.suppress(
            self.allowlist.selectors.iter().map(|entry| match entry {
                super::options::Selector::Path(pattern) => pattern.is_match(relative),
                super::options::Selector::Project(_) => false,
            }),
        )
    }
    fn unread_finding(&self, relative: &str, location: &Location) -> Option<RuleFinding> {
        let excused = self.suppress(relative, location.project.as_deref());
        (!excused && self.unread.fails())
            .then(|| self.unread.finding(relative, location, self.max_retries))
            .flatten()
    }
    /// Whether the allowlist names the file or the project of `location`.
    fn allows(&self, relative: &str, location: &Location) -> bool {
        let mut project = location.project.iter();
        self.allowlist.paths.is_match(relative)
            || project.any(|name| self.allowlist.projects.contains(name))
    }
    pub(super) fn finding(&self, relative: &str, location: &Location, target: &str, message: String) -> RuleFinding {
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

/// Whether nothing connects a call that could not be resolved to Playwright.
fn unrelated(location: &Location) -> bool {
    location.unresolved_reason.is_some()
        && location.playwright_candidates.is_empty()
        && location.playwright_import.is_none()
}

pub(super) fn source_findings(
    path: &Path,
    relative: &str,
    inputs: &Inputs<'_>,
    ctx: &RuleContext<'_>,
    demand: SourceDemand,
) -> Result<Vec<RuleFinding>> {
    let id = ctx.id;
    let Some(facts) = inputs.facts.and_then(|facts| facts.ts.get(path)) else {
        anyhow::bail!("{id}: missing prepared facts for {relative}");
    };
    if let Some(message) = &facts.parse_error {
        return unreadable(inputs, path, relative, id, message.clone());
    }
    let mut complete = true;
    let mut findings = Vec::new();
    let mut first_unresolved = None;
    let mut suppressions = None;
    for location in facts
        .test_reliability
        .iter()
        .filter(|location| demand.includes(location.origin))
    {
        if let Shape::UnreadRetry(..) = location.shape {
            if id == TEST_NO_RETRIES && !ctx.unread.judged_elsewhere(location) {
                if let Some(entries) = super::imported_projects::resolved(location) {
                    findings.extend(super::imported_projects::findings(inputs.root, relative, entries, ctx, &mut complete));
                } else {
                    complete = false;
                    findings.extend(ctx.unread_finding(relative, location));
                }
            }
            continue;
        }
        let detail = finding_details(location, id, ctx.max_retries);
        let malformed = location.malformed_playwright_fixture.is_some();
        let uncertain_retry = (malformed || location.unresolved_reason.is_some())
            && id == TEST_NO_RETRIES
            && matches!(location.shape, Shape::Retry(..));
        if detail.is_none() && !uncertain_retry {
            continue;
        }
        let configured = ctx.configures(location);
        if !malformed && !configured && unrelated(location) {
            continue;
        }
        if !malformed
            && ((location.unresolved_reason.is_none() && location.playwright_import.is_none())
                || (configured && location.playwright_import.is_some()))
        {
            if let Some((target, message)) = detail {
                if ctx.suppress(relative, location.project.as_deref()) {
                    continue;
                }
                findings.push(ctx.finding(relative, location, target, message));
            }
            continue;
        }
        complete = false;
        if ctx.allows(relative, location) {
            continue;
        }
        let unresolved = unresolved_binding_message(relative, id, location);
        let index = suppressions.get_or_insert_with(|| inputs.sources.suppressions_for_path(path));
        if index
            .as_ref()
            .and_then(|idx| idx.matching(id, location.line.try_into().ok(), true))
            .is_some()
        {
            findings.push(ctx.finding(relative, location, "unresolved", unresolved));
            continue;
        }
        if let Some(session) = inputs.session.filter(|s| s.partial_checks_enabled()) {
            session.record_check_failure(CheckFailure {
                consumer: id.into(),
                file: Some(PathBuf::from(relative)),
                property: None,
                message: unresolved,
            });
        } else if first_unresolved.is_none() {
            first_unresolved = Some(unresolved);
        }
    }
    if let Some(message) = first_unresolved {
        return Err(CheckInputFailure::source(relative, message).into());
    }
    if complete {
        ctx.audit.checked(path);
    }
    Ok(findings)
}

pub(in crate::codebase::rules::test_reliability) fn unreadable(
    inputs: &Inputs<'_>,
    path: &Path,
    relative: &str,
    id: &str,
    message: String,
) -> Result<Vec<RuleFinding>> {
    let goal = format!("{id} can verify its test settings");
    let message = no_mistakes_rule_kernel::syntax::unparsed_file_message(&message, &goal);
    if reread_source(inputs.sources, path)
        .is_some_and(|source| has_disable_file_comment(&source, id))
    {
        return Ok(vec![RuleFinding {
            rule: id.into(),
            file: relative.into(),
            line: 1,
            message,
            import: None,
            target: Some("unanalyzable".into()),
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        }]);
    }
    Err(CheckInputFailure {
        file: Some(PathBuf::from(relative)),
        property: None,
        message,
    }
    .into())
}
