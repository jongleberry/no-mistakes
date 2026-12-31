use no_mistakes_core::codebase::dependencies::graph::EdgeKind;
use no_mistakes_core::tests::args::TestFramework;

/// Browser-only grouping must not discard genuine integration route
/// dependencies from the actual runner's Dependencies group.
pub(super) fn is_browser_coverage(framework: TestFramework, edges: &[EdgeKind]) -> bool {
    framework == TestFramework::Playwright
        && edges.iter().any(|edge| {
            matches!(
                edge,
                EdgeKind::RouteTest | EdgeKind::Layout | EdgeKind::Selector
            )
        })
}
