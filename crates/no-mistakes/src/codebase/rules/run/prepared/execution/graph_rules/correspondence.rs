use super::{test_correspondence, Baselines, GraphRuleRequest, Result, RuleFinding};

pub(super) fn collect(
    request: &GraphRuleRequest<'_>,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    baselines: &mut Baselines,
    findings: &mut Vec<RuleFinding>,
    advisories: &mut Vec<RuleFinding>,
) -> Result<()> {
    super::collect_diagnostics_rule(
        request,
        session,
        test_correspondence::RULE_ID,
        "analysis.rules.test-correspondence",
        |graph| {
            let result = test_correspondence::check(
                request.root,
                request.config,
                graph,
                request.shared.graph_file_universe(),
                request.sources,
                baselines,
            );
            if result.is_err() {
                baselines.fail();
            }
            result
        },
        findings,
        advisories,
    )
}
