//! Expanded, unfollowed, and glob-based diagnostics for one file.

use super::super::extract::{
    Ancestor, FileControls, Item, Kind, Location, ReportMode, UnanalyzableReason,
};
use super::super::link::{EscapeCause, Link, Slot};
use std::path::Path;

/// What each JSX use in `file` passes into a component's control.
pub(super) fn used(
    link: &Link<'_>,
    path: &Path,
    file: &FileControls,
    check_interactive: bool,
) -> Vec<Location> {
    let mut locations = Vec::new();
    for (line, item, outer) in &file.rendered {
        for item in link.expand(path, item, false, check_interactive) {
            let kind = match outer {
                Ancestor::Definite(tag) => item.inside(tag, check_interactive),
                Ancestor::UncertainLink
                    if matches!(item, Item::Control(_))
                        || (check_interactive && matches!(item, Item::Interactive(_))) =>
                {
                    Some(Kind::Unanalyzable(UnanalyzableReason::UncertainHref))
                }
                _ => item.possible(check_interactive),
            };
            if let Some(kind) = kind {
                locations.push(Location {
                    line: *line,
                    kind,
                    mode: ReportMode::Always,
                });
            }
        }
    }
    for found in file.uses.iter().filter(|found| !found.items.is_empty()) {
        let slot = link.slot(path, &found.target);
        if matches!(slot, Slot::Open) {
            continue;
        }
        for (line, item) in &found.items {
            for item in link.expand(path, item, true, check_interactive) {
                let kind = match slot {
                    Slot::Inside(outer) => item.inside(outer, check_interactive),
                    _ => item.possible(check_interactive),
                };
                if let Some(kind) = kind {
                    locations.push(Location {
                        line: *line,
                        kind,
                        mode: ReportMode::Always,
                    });
                }
            }
        }
    }
    locations
}

/// The advisories of components whose uses cannot all be checked: handed on in
/// a form that is not followed, or exported when there is no graph.
pub(super) fn unfollowed(link: &Link<'_>, path: &Path, file: &FileControls) -> Vec<Location> {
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
                Some(EscapeCause::Direct) => {
                    UnanalyzableReason::UntracedChildren("children".into())
                }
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
                None if exported => UnanalyzableReason::UntracedChildren("children".into()),
                None => return None,
            };
            Some((component, reason))
        })
        .flat_map(|(component, reason)| {
            component.unfollowed.iter().map(move |line| Location {
                line: *line,
                kind: Kind::Unanalyzable(reason.clone()),
                mode: ReportMode::Always,
            })
        })
        .collect()
}

pub(super) fn unread_globs(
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
            mode: ReportMode::Always,
        })
        .collect()
}
