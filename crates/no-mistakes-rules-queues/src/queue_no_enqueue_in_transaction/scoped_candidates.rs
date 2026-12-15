use super::analyze::{any_candidate_matches, is_ambiguous};
use super::analyze_callback::any_global_callback;
use super::host::TransactionRuleHost;
use super::receivers::FileEnv;
use super::reexports::{self, ResolvedApi};
use super::{scoped_finding, unanalyzable};
use crate::call_graph::CallSiteView;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;

pub(super) const UNRESOLVED: &str = "call target or execution timing is unresolved inside the transaction handle scope; call a statically known publisher after commit";

pub(super) fn ambiguous_publisher<H: TransactionRuleHost>(
    env: &FileEnv<'_, H>,
    site: &H::Site,
) -> bool {
    is_ambiguous(site)
        && (site.has_unknown_target()
            || any_global_callback(site)
            || any_candidate_matches(site, |api| {
                matches!(
                    reexports::follow_export(
                        env.ctx,
                        site.file(),
                        api.0,
                        api.1,
                        &|module, export| {
                            env.ctx.targets.publishers.contains(&(module, export))
                        }
                    ),
                    ResolvedApi::Target(..) | ResolvedApi::Unanalyzable
                )
            }))
}

pub(super) fn report<'a, H: TransactionRuleHost>(
    env: &FileEnv<'_, H>,
    diagnostics: &mut AnalysisDiagnostics,
    candidates: impl Iterator<Item = (&'a H::Site, Option<(String, String)>)>,
) where
    H::Site: 'a,
{
    for (site, api) in candidates {
        if let Some((module, export)) = api {
            diagnostics.findings.push(scoped_finding(
                env.ctx,
                site,
                (module.as_str(), export.as_str()),
            ));
        } else {
            diagnostics.unanalyzable(env.ctx.policy, unanalyzable(env.ctx, site, UNRESOLVED));
        }
    }
}

#[cfg(test)]
#[path = "scoped_candidates_tests.rs"]
mod tests;
