use super::{findings::RuleContext, options, unread::Unread, Allowlist, Shape};
use crate::codebase::ts_source::relative_slash_path;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_testing::test_reliability::{finding_details, ImportedLocation};
use std::path::Path;

pub(super) fn findings(
    root: &Path,
    config_relative: &str,
    entries: &[ImportedLocation],
    ctx: &RuleContext<'_>,
    complete: &mut bool,
) -> Vec<RuleFinding> {
    let mut found = Vec::new();
    for entry in entries {
        let entry_relative = relative_slash_path(root, &entry.file);
        let project = entry.location.project.as_deref();
        match entry.location.shape {
            Shape::UnreadRetry(..) => {
                *complete = false;
                let entry_excused = ctx.suppress(&entry_relative, project);
                let config_excused = ctx.suppress_path(config_relative);
                if !entry_excused && !config_excused && ctx.unread.fails() {
                    found.extend(ctx.unread.finding(&entry_relative, &entry.location, ctx.max_retries));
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
    entries: &[ImportedLocation],
    allowlist: &Allowlist,
    unread: &Unread<'_>,
    max_retries: u64,
    custom_message: Option<&str>,
) -> Vec<RuleFinding> {
    let mut found = Vec::new();
    for entry in entries {
        if !matches!(entry.location.shape, Shape::UnreadRetry(..)) {
            continue;
        }
        let entry_relative = relative_slash_path(root, &entry.file);
        let project = entry.location.project.as_deref();
        let mut selectors = allowlist.selectors.iter();
        if selectors.any(|e: &options::Selector| e.matches(&entry_relative, project))
            || allowlist.paths.is_match(config_relative)
        {
            continue;
        }
        let mut finding = unread.finding(&entry_relative, &entry.location, max_retries);
        if let Some((finding, message)) = finding.as_mut().zip(custom_message) {
            finding.message = with_message(Some(message), std::mem::take(&mut finding.message));
        }
        found.extend(finding);
    }
    found
}
