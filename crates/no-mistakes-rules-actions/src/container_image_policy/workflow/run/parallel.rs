//! Ordering of Docker facts among steps in one `parallel` group.

use super::built::{BuildCertainty, BuiltImages};
use super::{insert_action_build, judge, scan_event, Event};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;

/// Scan each branch without giving it the certain output of a sibling. A
/// sibling build can finish first, so it is an uncertain local image there;
/// only the implicit wait at the end makes finished builds available later.
pub(super) fn scan_group(
    context: &judge::ScanContext<'_>,
    events: &[Event],
    base: &BuiltImages,
    diagnostics: &mut AnalysisDiagnostics,
) -> (bool, BuiltImages) {
    let possible: Vec<_> = events
        .iter()
        .map(|event| potential_builds(context, event))
        .collect();
    let mut after = base.clone();
    let mut complete = true;
    for (index, event) in events.iter().enumerate() {
        let mut branch = base.clone();
        for (other, builds) in possible.iter().enumerate() {
            if other != index {
                branch.merge(builds);
            }
        }
        complete &= scan_event(context, event, diagnostics, &mut branch);
        after.merge(&branch);
    }
    (complete, after)
}

fn potential_builds(context: &judge::ScanContext<'_>, event: &Event) -> BuiltImages {
    let mut built = BuiltImages::default();
    match event {
        Event::Build(action_build) => insert_action_build(
            context.document,
            action_build,
            &mut built,
            BuildCertainty::Uncertain,
        ),
        Event::Run(step) => judge::collect_builds(context, step, &mut built),
    }
    built
}
