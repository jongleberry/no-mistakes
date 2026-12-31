use super::*;

pub(super) fn collect_swift_import_edges(
    facts: &crate::codebase::swift::SwiftFactMap,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    collect_scoped_swift_imports(facts, edges, interner, &SwiftScope::new(facts), || {});
}
