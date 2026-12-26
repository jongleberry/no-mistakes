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
    let mut after = base.clone();
    if removals.iter().any(|removal| *removal) {
        after.invalidate_all();
    }
    let mut complete = true;
    let mut after_exports = exported.clone();
    for (index, event) in events.iter().enumerate() {
        let mut branch = base.clone();
        if removals
            .iter()
            .enumerate()
            .any(|(other, removal)| *removal && other != index)
        {
            branch.invalidate_all();
        }
        for (other, (builds, _)) in possible.iter().enumerate() {
            if other != index {
                branch.merge(builds);
            }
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
    if removals.iter().any(|removal| *removal) {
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
