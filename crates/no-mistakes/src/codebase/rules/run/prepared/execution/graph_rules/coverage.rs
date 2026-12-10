use super::*;
use crate::codebase::check_outcome::CheckInputFailure;
use crate::codebase::rules::coverage_producer_assertion_owner::{check, config::Options, RULE_ID};

pub(super) fn collect(
    request: &GraphRuleRequest<'_>,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    findings: &mut Vec<RuleFinding>,
    advisories: &mut Vec<RuleFinding>,
) -> Result<()> {
    super::collect_diagnostics_rule(
        request,
        session,
        RULE_ID,
        "analysis.rules.coverage-producer-assertion-owner",
        |graph| {
            let result = check(
                request.root,
                request.config,
                graph,
                request.shared,
                request
                    .sources
                    .expect("coverage ownership requires prepared sources"),
            );
            if result
                .as_ref()
                .is_err_and(|error| error.is::<CheckInputFailure>())
            {
                if let Some(session) = session.filter(|session| session.partial_checks_enabled()) {
                    // Findings can only be attributed to configured producers.
                    for application in request.config.rule_applications(RULE_ID) {
                        let options: Options = application.try_rule_options()?;
                        for file in options.producer_paths(request.root) {
                            session.record_check_file_analysis_gap(RULE_ID, &file);
                        }
                    }
                }
            }
            result
        },
        findings,
        advisories,
    )
}
