//! The findings of one selected file.

use super::extract::{Ancestor, FileControls, Item, Kind, Location, UnanalyzableReason};
use super::link::{EscapeCause, Link, Slot};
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

/// What each JSX use in `file` passes into a component's control.
fn used(link: &Link<'_>, path: &Path, file: &FileControls) -> Vec<Location> {
    let mut locations = Vec::new();
    for (line, item, outer) in &file.rendered {
        for item in link.expand(path, item, false) {
            let kind = match outer {
                Ancestor::Definite(tag) => item.inside(tag),
                Ancestor::UncertainLink if matches!(item, Item::Control(_)) => {
                    Kind::Unanalyzable(UnanalyzableReason::UncertainHref)
                }
                _ => item.possible(),
            };
            locations.push(Location { line: *line, kind });
        }
    }
    for found in file.uses.iter().filter(|found| !found.items.is_empty()) {
        let slot = link.slot(path, &found.target);
        if matches!(slot, Slot::Open) {
            continue;
        }
        for (line, item) in &found.items {
            for item in link.expand(path, item, true) {
                let kind = match slot {
                    Slot::Inside(outer) => item.inside(outer),
                    _ => item.possible(),
                };
                locations.push(Location { line: *line, kind });
            }
        }
    }
    locations
}

/// The advisories of components whose uses cannot all be checked: handed on in
/// a form that is not followed, or exported when there is no graph.
fn unfollowed(link: &Link<'_>, path: &Path, file: &FileControls) -> Vec<Location> {
    if !file
        .components
        .values()
        .any(|component| !component.unfollowed.is_empty())
    {
        return Vec::new();
    }
    let escaped = link.escaped();
    file.components
        .iter()
        .filter(|(_, component)| !component.unfollowed.is_empty())
        .filter_map(|(name, component)| {
            let exported = !link.has_graph()
                && file
                    .exports
                    .keys()
                    .any(|export_name| link.export_resolves_to(path, export_name, name));
            let reason = match escaped.get(&(path.to_path_buf(), (*name).clone())) {
                Some(EscapeCause::Direct) => UnanalyzableReason::UntracedChildren,
                Some(EscapeCause::DynamicLoad {
                    file,
                    line,
                    has_prefix,
                }) => UnanalyzableReason::UnfollowedDynamicLoad {
                    file: file.clone(),
                    line: *line,
                    has_prefix: *has_prefix,
                },
                Some(EscapeCause::UnreadGlob { file, line }) => {
                    UnanalyzableReason::UnfollowedUnreadGlob {
                        file: file.clone(),
                        line: *line,
                    }
                }
                None if exported => UnanalyzableReason::UntracedChildren,
                None => return None,
            };
            Some((component, reason))
        })
        .flat_map(|(component, reason)| {
            component.unfollowed.iter().map(move |line| Location {
                line: *line,
                kind: Kind::Unanalyzable(reason.clone()),
            })
        })
        .collect()
}

fn unread_globs(
    link: &Link<'_>,
    path: &Path,
    ts: &no_mistakes_core::codebase::ts_source::facts::TsFileFacts,
) -> Vec<Location> {
    let mut lines: Vec<usize> = link
        .unread_globs(path, ts)
        .into_iter()
        .map(|glob| glob.line.max(1) as usize)
        .collect();
    lines.sort_unstable();
    lines.dedup();
    lines
        .into_iter()
        .map(|line| Location {
            line,
            kind: Kind::Unanalyzable(UnanalyzableReason::UnreadGlob),
        })
        .collect()
}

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
    let mut extra = used(link, path, controls);
    extra.extend(unfollowed(link, path, controls));
    extra.extend(unread_globs(link, path, &file_facts.ts));
    let mut diagnostics = AnalysisDiagnostics::default();
    for location in controls.locations.iter().chain(&extra) {
        let (target, default_message) = match &location.kind {
            Kind::Nested { inner, outer } => (
                None,
                format!("<{inner}> is nested inside <{outer}>. Move the inner control outside the outer control and render them as sibling elements."),
            ),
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
