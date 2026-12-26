use super::{findings::RuleContext, Shape};
use crate::codebase::ts_source::relative_slash_path;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rules_testing::test_reliability::{finding_details, ImportedLocation};
use std::path::Path;

pub(super) fn findings(
    root: &Path,
    config_relative: &str,
    entries: &[ImportedLocation],
    ctx: &RuleContext<'_>,
    complete: &mut bool,
    out: &mut AnalysisDiagnostics,
) {
    for entry in entries {
        let entry_relative = relative_slash_path(root, &entry.file);
        let project = entry.location.project.as_deref();
        match entry.location.shape {
            Shape::UnreadRetry(..) | Shape::UnreadSerial(..) => {
                *complete = false;
                let entry_excused = ctx.suppress(&entry_relative, project);
                let config_excused = ctx.suppress_path(config_relative);
                if !entry_excused && !config_excused {
                    if let Some(finding) =
                        ctx.unread
                            .finding(&entry_relative, &entry.location, ctx.max_retries)
                    {
                        out.unanalyzable(ctx.unread.policy, finding);
                    }
                }
            }
            _ => {
                let Some((target, message)) =
                    finding_details(&entry.location, ctx.id, ctx.max_retries)
                else {
                    continue;
                };
                let entry_excused = ctx.suppress(&entry_relative, project);
                let config_excused = ctx.suppress_path(config_relative);
                if !entry_excused && !config_excused {
                    out.findings
                        .push(ctx.finding(&entry_relative, &entry.location, target, message));
                }
            }
        }
    }
}
