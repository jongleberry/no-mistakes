use super::RustMembers;
use crate::codebase::dependencies::graph::rust_test_facts::ExternalPaths;
use std::collections::BTreeSet;

/// Read what the paths of one file say: the names after `::` on a path that
/// starts in a dependency, and what each name is written after.
pub(super) fn read_paths(
    members: &mut RustMembers,
    external: &ExternalPaths,
    dependencies: &BTreeSet<String>,
) {
    // A `use` is not among the dotted paths, so take those too. Only its last
    // segment is the imported name: the ones before it are modules.
    let imported = external.paths.iter().filter(|(_, import)| *import);
    let imported = imported.map(|(segments, _)| (segments.clone(), true));
    let dotted = members.paths.iter().chain(&members.type_paths);
    let dotted = dotted.map(|path| path.split('.').map(str::to_string).collect::<Vec<_>>());
    let dotted = dotted.map(|segments| (segments, false));
    for (segments, import) in dotted.chain(imported) {
        let Some(expanded) = external.expand(&segments) else {
            continue;
        };
        for pair in expanded.windows(2) {
            let after = members.written_after.entry(pair[1].clone()).or_default();
            after.insert(pair[0].clone());
        }
        if expanded
            .first()
            .is_some_and(|head| dependencies.contains(head))
        {
            let first = if import { segments.len() - 1 } else { 1 };
            let names = segments.into_iter().skip(first.max(1));
            members.dependency_names.extend(names);
        }
    }
}
