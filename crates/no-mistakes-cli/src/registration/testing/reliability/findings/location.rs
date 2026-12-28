use super::super::imported_projects;
use super::super::{Inputs, Location, Shape, PLAYWRIGHT_NO_SERIAL, TEST_NO_RETRIES};
use super::RuleContext;
use no_mistakes_core::codebase::check_outcome::CheckFailure;
use no_mistakes_core::codebase::ts_source::SourceDisableComments;
use no_mistakes_core::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::suppression::SuppressionIndex;
use no_mistakes_rules_testing::test_reliability::{finding_details, unresolved_binding_message};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) struct ScanState<'a> {
    config: &'a str,
    pub(super) complete: bool,
    pub(super) out: AnalysisDiagnostics,
    pub(super) first_unresolved: Option<String>,
    suppressions: Option<Option<Arc<SourceDisableComments>>>,
}

impl<'a> ScanState<'a> {
    pub(super) fn new(config: &'a str) -> Self {
        Self {
            config,
            complete: true,
            out: AnalysisDiagnostics::default(),
            first_unresolved: None,
            suppressions: None,
        }
    }

    fn suppressed(&self, ctx: &RuleContext<'_>, relative: &str, location: &Location) -> bool {
        // Audit both paths, even when the module already has an exception.
        let source = ctx.suppress(relative, location.project.as_deref());
        let importer = self.config != relative && ctx.suppress_path(self.config);
        source || importer
    }
}

/// Whether nothing connects a call that could not be resolved to Playwright.
fn unrelated(location: &Location) -> bool {
    location.unresolved_reason.is_some()
        && location.playwright_candidates.is_empty()
        && location.playwright_import.is_none()
}

fn is_confirmed(location: &Location, malformed: bool, configured: bool) -> bool {
    !malformed
        && ((location.unresolved_reason.is_none() && location.playwright_import.is_none())
            || (configured && location.playwright_import.is_some()))
}

pub(super) fn inspect_location(
    path: &Path,
    relative: &str,
    inputs: &Inputs<'_>,
    ctx: &RuleContext<'_>,
    location: &Location,
    state: &mut ScanState<'_>,
) {
    let malformed = location.malformed_playwright_fixture.is_some();
    let configured = ctx.configures(location);
    let confirmed = is_confirmed(location, malformed, configured);
    let shape = location.shape.at_retry_limit(ctx.max_retries);
    let needs_unresolved = if matches!(shape, Shape::UnreadRetry(..) | Shape::UnreadSerial(..)) {
        handle_unread(
            relative, inputs, ctx, location, malformed, configured, confirmed, state,
        )
    } else {
        handle_regular(
            relative, ctx, location, malformed, configured, confirmed, state,
        )
    };
    if needs_unresolved {
        record_unresolved(path, relative, inputs, ctx, location, state);
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "single-location helper shares classification flags and mutable scan state"
)]
fn handle_unread(
    relative: &str,
    inputs: &Inputs<'_>,
    ctx: &RuleContext<'_>,
    location: &Location,
    malformed: bool,
    configured: bool,
    confirmed: bool,
    state: &mut ScanState<'_>,
) -> bool {
    let matches_rule = match location.shape.at_retry_limit(ctx.max_retries) {
        Shape::UnreadRetry(..) => ctx.id == TEST_NO_RETRIES,
        Shape::UnreadSerial(..) => ctx.id == PLAYWRIGHT_NO_SERIAL,
        _ => false,
    };
    if !matches_rule {
        return false;
    }
    if confirmed {
        if !ctx.unread.judged_elsewhere(location) {
            if let Some((path, entries)) = ctx.unread.listed(location) {
                let module =
                    no_mistakes_core::codebase::ts_source::relative_slash_path(inputs.root, path);
                for entry in entries {
                    inspect_location(path, &module, inputs, ctx, entry, state);
                }
            } else if let Some(entries) = imported_projects::resolved(location) {
                imported_projects::findings(
                    inputs.root,
                    relative,
                    entries,
                    ctx,
                    &mut state.complete,
                    &mut state.out,
                );
            } else {
                state.complete = false;
                if !state.suppressed(ctx, relative, location) {
                    ctx.record_unread(relative, location, &mut state.out);
                }
            }
        }
        return false;
    }
    !(ctx.unread.policy == Unanalyzable::Ignore
        || (!malformed && !configured && unrelated(location)))
}

fn handle_regular(
    relative: &str,
    ctx: &RuleContext<'_>,
    location: &Location,
    malformed: bool,
    configured: bool,
    confirmed: bool,
    state: &mut ScanState<'_>,
) -> bool {
    let detail = finding_details(location, ctx.id, ctx.max_retries);
    let uncertain_retry = (malformed || location.unresolved_reason.is_some())
        && ctx.id == TEST_NO_RETRIES
        && matches!(location.shape, Shape::Retry(..));
    if (detail.is_none() && !uncertain_retry) || (!malformed && !configured && unrelated(location))
    {
        return false;
    }
    if confirmed {
        if let Some((target, message)) = detail {
            if !state.suppressed(ctx, relative, location) {
                state
                    .out
                    .findings
                    .push(ctx.finding(relative, location, target, message));
            }
        }
        return false;
    }
    true
}

fn record_unresolved(
    path: &Path,
    relative: &str,
    inputs: &Inputs<'_>,
    ctx: &RuleContext<'_>,
    location: &Location,
    state: &mut ScanState<'_>,
) {
    state.complete = false;
    if ctx.allows(relative, location) {
        return;
    }
    let unresolved = unresolved_binding_message(relative, ctx.id, location);
    let index = state
        .suppressions
        .get_or_insert_with(|| inputs.sources.suppressions_for_path(path));
    if index
        .as_ref()
        .and_then(|idx| idx.matching(ctx.id, location.line.try_into().ok(), true))
        .is_some()
    {
        state
            .out
            .findings
            .push(ctx.finding(relative, location, "unresolved", unresolved));
        return;
    }
    if let Some(session) = inputs.session.filter(|s| s.partial_checks_enabled()) {
        session.record_check_failure(CheckFailure {
            consumer: ctx.id.into(),
            file: Some(PathBuf::from(relative)),
            property: None,
            message: unresolved,
        });
    } else if state.first_unresolved.is_none() {
        state.first_unresolved = Some(unresolved);
    }
}
