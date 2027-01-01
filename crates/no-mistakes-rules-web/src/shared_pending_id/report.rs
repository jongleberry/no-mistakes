//! Diagnostic formatting and parse-error handling for `react-no-shared-pending-id`.

use super::analyze::{analyze_file, IssueKind};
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
) -> Result<AnalysisDiagnostics> {
    let file = relative_slash_path(root, path);
    let (link, file_facts) = link
        .and_then(|link| Some((link, link.facts().ts.get(path)?)))
        .with_context(|| format!("{RULE_ID}: missing prepared facts for {file}"))?;
    if let Some(message) = &file_facts.parse_error {
        if reread_source(sources, path).is_some_and(|source| {
            no_mistakes_core::codebase::ts_source::has_disable_file_comment(&source, RULE_ID)
        }) {
            return Ok(AnalysisDiagnostics::default());
        }
        return Err(CheckInputFailure {
            file: Some(PathBuf::from(file)),
            property: None,
            message: format!(
                "{message}. Repair the file so {RULE_ID} can verify pending row state."
            ),
        }
        .into());
    }
    let mut diagnostics = AnalysisDiagnostics::default();
    for issue in analyze_file(link, path) {
        let issue_file = relative_slash_path(root, &issue.file);
        let (is_unanalyzable, target, default_message) = match issue.kind {
            IssueKind::SharedPendingId {
                release_file,
                release_line,
                same_file,
            } => {
                let release_site = if same_file {
                    format!("line {release_line}")
                } else {
                    format!("{release_file}:{release_line}")
                };
                (
                    false,
                    None,
                    format!(
                        "Row action is guarded by a single shared state compared to this row's ID, while the awaited write unconditionally clears it at {release_site}. Clicking another row overwrites the ID and unlocks the first row, and the first write finishing clears the second row's lock, allowing duplicate writes. Track pending IDs in a Set/Record, disable every row while any write is pending, or move the state into each mounted row."
                    ),
                )
            }
            IssueKind::UnanalyzableKey => (
                true,
                Some("unanalyzable".into()),
                "Cannot verify that the guard and pending state use the same repeated row key. Use the same direct row property or local ID in the guard, action arguments and setter.".into(),
            ),
            IssueKind::UnanalyzableChild => (
                true,
                Some("unanalyzable".into()),
                "Cannot follow the pending row action into this component. Use a locally resolvable component within three child levels, or verify that rows have independent locks.".into(),
            ),
            IssueKind::UnanalyzableAction => (
                true,
                Some("unanalyzable".into()),
                "Cannot trace the guarded row action to a handler. Pass a local handler directly or inline the pending state update, awaited operation and cleanup.".into(),
            ),
            IssueKind::UnanalyzableHook { hook_name } => (
                true,
                Some("unanalyzable".into()),
                format!(
                    "Row action guard depends on `{hook_name}` whose state, write, and cleanup wiring cannot be resolved. Inline or export the hook locally, or suppress with a reason."
                ),
            ),
            IssueKind::UnanalyzableSetterEscape { state_line } => (
                true,
                Some("unanalyzable".into()),
                format!(
                    "State declared at line {state_line} passes its setter to an unresolved callee in a list component, so concurrent overwrite and cleanup cannot be proven."
                ),
            ),
        };
        let finding = RuleFinding {
            rule: RULE_ID.into(),
            file: issue_file,
            line: issue.line,
            message: with_message(custom_message, default_message),
            import: None,
            target,
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        };
        if is_unanalyzable {
            diagnostics.unanalyzable(policy, finding);
        } else {
            diagnostics.findings.push(finding);
        }
    }
    Ok(diagnostics)
}
