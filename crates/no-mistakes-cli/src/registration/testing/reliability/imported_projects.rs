use super::{findings::RuleContext, unread::Unread, Location, Shape, TEST_NO_RETRIES};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_testing::test_reliability::{finding_details, ImportedLocation};
use std::path::Path;

pub(super) struct Resolved<'a> {
    entries: &'a [ImportedLocation],
    override_site: Option<&'a Location>,
}

pub(super) fn resolved(location: &Location) -> Option<Resolved<'_>> {
    let entries = location.resolved_projects.as_deref()?;
    let layered = location
        .settings_import
        .as_ref()
        .is_some_and(|s| s.may_be_overridden);
    Some(Resolved {
        entries,
        override_site: layered.then_some(location),
    })
}

enum UnreadSite<'a> {
    Source(&'a str, &'a Location),
    Override(&'a str, &'a Location),
}

impl UnreadSite<'_> {
    fn finding(self, unread: &Unread<'_>, max: u64) -> Option<RuleFinding> {
        match self {
            Self::Source(file, entry) => unread.finding(file, entry, max),
            Self::Override(file, site) => {
                let mut finding = unread.finding(file, site, max)?;
                finding.message = format!(
                    "cannot determine Playwright retries: a later config layer may replace a retry count above {max} in this imported project list. Lower the count in the list or write the projects as object literals in one config."
                );
                Some(finding)
            }
        }
    }
}

impl Resolved<'_> {
    /// Keep source allowlists and unread entries intact. Only a potential
    /// violation depends on whether a later project replaces this count.
    fn unread_site<'a>(
        &'a self,
        config: &'a str,
        source: &'a str,
        entry: &'a Location,
        id: &str,
        max: u64,
    ) -> Option<UnreadSite<'a>> {
        match entry.shape.at_retry_limit(max) {
            Shape::UnreadRetry(..) | Shape::UnreadSerial(..) => {
                Some(UnreadSite::Source(source, entry))
            }
            Shape::Retry(_, count) | Shape::ReplaceableRetry(_, count)
                if id == TEST_NO_RETRIES && count.is_none_or(|count| count > max) =>
            {
                Some(UnreadSite::Override(config, self.override_site?))
            }
            _ => None,
        }
    }
}

pub(super) fn findings(
    root: &Path,
    config_relative: &str,
    resolved: Resolved<'_>,
    ctx: &RuleContext<'_>,
    complete: &mut bool,
    out: &mut AnalysisDiagnostics,
) {
    for entry in resolved.entries {
        let entry_relative = relative_slash_path(root, &entry.file);
        let project = entry.location.project.as_deref();
        match resolved.unread_site(
            config_relative,
            &entry_relative,
            &entry.location,
            ctx.id,
            ctx.max_retries,
        ) {
            Some(site) => {
                *complete = false;
                let entry_excused = ctx.suppress(&entry_relative, project);
                let config_excused = ctx.suppress_path(config_relative);
                if !entry_excused && !config_excused {
                    if let Some(finding) = site.finding(&ctx.unread, ctx.max_retries) {
                        out.unanalyzable(ctx.unread.policy, finding);
                    }
                }
            }
            None => {
                let Some((target, message)) =
                    finding_details(&entry.location, ctx.id, ctx.max_retries)
                else {
                    continue;
                };
                let entry_excused = ctx.suppress(&entry_relative, project);
                let config_excused = ctx.suppress_path(config_relative);
                if !entry_excused && !config_excused {
                    out.findings.push(ctx.finding(
                        &entry_relative,
                        &entry.location,
                        target,
                        message,
                    ));
                }
            }
        }
    }
}
