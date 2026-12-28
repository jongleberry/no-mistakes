//! Ordering of Docker facts among steps in one `parallel` group.

use super::built::{BuildCertainty, BuiltImages};
use super::event::{insert_action_build, scan_event, Event};
use super::{judge, ExportedEnv};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;

/// Scan each branch without giving it the certain output of a sibling. A
/// sibling build can finish first, so it is an uncertain local image there;
/// only the implicit wait at the end makes finished builds available later.
pub(super) fn scan_group(
    context: &judge::ScanContext<'_>,
    events: &[Event],
    base: &BuiltImages,
    exported: &mut ExportedEnv,
    diagnostics: &mut AnalysisDiagnostics,
) -> (bool, BuiltImages) {
    let possible: Vec<_> = events
        .iter()
        .map(|event| potential_builds(context, event))
        .collect();
    let removals: Vec<_> = possible.iter().map(|(_, removal)| *removal).collect();
    let removal_count = removals.iter().filter(|removal| **removal).count();
    let build_indexes: Vec<_> = possible
        .iter()
        .enumerate()
        .filter_map(|(index, (builds, _))| (!builds.is_empty()).then_some(index))
        .collect();
    let mut after = base.clone();
    if removal_count > 0 {
        after.invalidate_all();
    }
    let mut complete = true;
    let mut after_exports = exported.clone();
    for (index, event) in events.iter().enumerate() {
        let mut branch = base.clone();
        if removal_count - usize::from(removals[index]) > 0 {
            branch.invalidate_all();
        }
        for other in build_indexes
            .iter()
            .copied()
            .filter(|other| *other != index)
        {
            branch.merge(&possible[other].0);
        }
        let mut branch_exports = exported.clone();
        complete &= scan_event(
            context,
            event,
            diagnostics,
            &mut branch,
            &mut branch_exports,
        );
        after_exports.merge(&branch_exports);
        after.merge(&branch);
    }
    if removal_count > 0 {
        after.invalidate_all();
    }
    *exported = after_exports;
    (complete, after)
}

fn potential_builds(context: &judge::ScanContext<'_>, event: &Event) -> (BuiltImages, bool) {
    let mut built = BuiltImages::default();
    let removal = match event {
        Event::Build(action_build) => {
            insert_action_build(
                context.document,
                action_build,
                &mut built,
                BuildCertainty::Uncertain,
                None,
            );
            false
        }
        Event::Run(step) => judge::collect_builds(context, step, &mut built),
    };
    (built, removal)
}
