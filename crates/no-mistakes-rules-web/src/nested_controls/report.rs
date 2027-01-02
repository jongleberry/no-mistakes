//! The findings of one selected file.

mod extra;

use super::extract::{Kind, ReportMode, UnanalyzableReason};
use super::link::Link;
use super::RULE_ID;
use anyhow::{Context, Result};
use no_mistakes_core::codebase::check_outcome::CheckInputFailure;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::reread_source;
use std::path::{Path, PathBuf};

pub(super) fn check_file(
    root: &Path,
    path: &Path,
    link: Option<&Link<'_>>,
    sources: &SourceStore,
    custom_message: Option<&str>,
    policy: Unanalyzable,
    check_interactive: bool,
) -> Result<AnalysisDiagnostics> {
    let file = relative_slash_path(root, path);
    let (link, file_facts) = link
        .and_then(|link| Some((link, link.facts().ts.get(path)?)))
        .with_context(|| format!("{RULE_ID}: missing prepared JSX facts for {file}"))?;
    if let Some(message) = &file_facts.parse_error {
        if reread_source(sources, path).is_some_and(|source| {
            no_mistakes_core::codebase::ts_source::has_disable_file_comment(&source, RULE_ID)
        }) {
            return Ok(AnalysisDiagnostics::default());
        }
        return Err(CheckInputFailure {
            file: Some(PathBuf::from(file)),
            property: None,
            message: format!("{message}. Repair the JSX so {RULE_ID} can verify control nesting."),
        }
        .into());
    }
    let controls = link
        .file(path)
        .with_context(|| format!("{RULE_ID}: missing prepared nesting facts for {file}"))?;
    let mut extra = extra::used(link, path, controls, check_interactive);
    extra.extend(extra::unfollowed(link, path, controls));
    extra.extend(extra::unread_globs(link, path, &file_facts.ts));
    let mut diagnostics = AnalysisDiagnostics::default();
    let active = |mode: ReportMode| match mode {
        ReportMode::Always => true,
        ReportMode::InteractiveOnly => check_interactive,
        ReportMode::NonInteractiveOnly => !check_interactive,
    };
    for location in controls
        .locations
        .iter()
        .filter(|loc| active(loc.mode))
        .chain(&extra)
    {
        let (target, default_message) = match &location.kind {
            Kind::Nested { inner, outer } => (
                None,
                format!("<{inner}> is nested inside <{outer}>. Move the inner control outside the outer control and render them as sibling elements."),
            ),
            Kind::NestedInteractive { inner, outer } => (None, inner.finding_message(outer)),
            Kind::Unanalyzable(UnanalyzableReason::MockChild(source, name, value)) => {
                let Err(reason) = link.mock_children(path, source, name) else {
                    continue;
                };
                (Some("unanalyzable".into()), format!("Cannot prove what `{value}` renders inside this mocked button or link. {reason}"))
            }
            Kind::Unanalyzable(reason) => (Some("unanalyzable".into()), reason.message()),
        };
        let finding = RuleFinding {
            rule: RULE_ID.into(),
            file: file.clone(),
            line: location.line,
            message: with_message(custom_message, default_message),
            import: None,
            target,
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        };
        if matches!(location.kind, Kind::Unanalyzable(_)) {
            diagnostics.unanalyzable(policy, finding);
        } else {
            diagnostics.findings.push(finding);
        }
    }
    Ok(diagnostics)
}
