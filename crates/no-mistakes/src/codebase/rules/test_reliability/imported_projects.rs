use super::{findings::RuleContext, options, unread::Unread, Allowlist, Location, Shape};
use crate::codebase::ts_source::relative_slash_path;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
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

impl Resolved<'_> {
    /// Keep source allowlists and unread entries intact. Only a potential
    /// violation depends on whether a later project replaces this count.
    fn unread_site<'a>(
        &'a self,
        config: &'a str,
        source: &'a str,
        entry: &'a Location,
        max: u64,
    ) -> Option<(&'a str, &'a Location)> {
        match entry.shape {
            Shape::UnreadRetry(..) => Some((source, entry)),
            Shape::Retry(_, count) | Shape::ReplaceableRetry(_, count)
                if count.is_none_or(|count| count > max) =>
            {
                Some((config, self.override_site?))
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
) -> Vec<RuleFinding> {
    let mut found = Vec::new();
    for entry in resolved.entries {
        let entry_relative = relative_slash_path(root, &entry.file);
        let project = entry.location.project.as_deref();
        match resolved.unread_site(
            config_relative,
            &entry_relative,
            &entry.location,
            ctx.max_retries,
        ) {
            Some((file, location)) => {
                *complete = false;
                let entry_excused = ctx.suppress(&entry_relative, project);
                let config_excused = ctx.suppress_path(config_relative);
                if !entry_excused && !config_excused && ctx.unread.fails() {
                    found.extend(ctx.unread.finding(file, location, ctx.max_retries));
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
                    found.push(ctx.finding(&entry_relative, &entry.location, target, message));
                }
            }
        }
    }
    found
}

pub(super) fn advisories(
    root: &Path,
    config_relative: &str,
    resolved: Resolved<'_>,
    allowlist: &Allowlist,
    unread: &Unread<'_>,
    max_retries: u64,
    custom_message: Option<&str>,
) -> Vec<RuleFinding> {
    let mut found = Vec::new();
    for entry in resolved.entries {
        let entry_relative = relative_slash_path(root, &entry.file);
        let Some((file, location)) = resolved.unread_site(
            config_relative,
            &entry_relative,
            &entry.location,
            max_retries,
        ) else {
            continue;
        };
        let project = entry.location.project.as_deref();
        let mut selectors = allowlist.selectors.iter();
        if selectors.any(|e: &options::Selector| e.matches(&entry_relative, project))
            || allowlist.paths.is_match(config_relative)
        {
            continue;
        }
        let mut finding = unread.finding(file, location, max_retries);
        if let Some((finding, message)) = finding.as_mut().zip(custom_message) {
            finding.message = with_message(Some(message), std::mem::take(&mut finding.message));
        }
        found.extend(finding);
    }
    found
}
