use super::super::coverage::{call_site, empty_graph};
use super::*;
use std::path::Path;

#[test]
fn group_keeps_disjoint_occurrences_and_exact_source_identities() {
    let file = Path::new("/repo/tests/a.ts");
    let sites = [
        call_site(file, "run", 1),
        call_site(file, "run", 1),
        call_site(file, "run", 2),
        call_site(file, "other", 2),
        call_site(Path::new("/repo/tests/b.ts"), "other", 2),
        call_site(file, "run", 1),
    ];
    let runs = group(&sites);
    assert_eq!(runs.len(), 5);
    assert_eq!(runs[0].1, 0..2);
    let mut nodes = FxHashMap::default();
    for (source, indices) in runs {
        for index in indices {
            assert_eq!(source, site_source_node(&sites[index]));
            record(&mut nodes, &source);
        }
    }
    assert_eq!(nodes[file][&2], site_source_node(&sites[3]));
}

#[test]
fn empty_graph_keeps_one_lazy_source_index() {
    let graph = empty_graph();
    let sources = CallSources::new(&graph);
    assert!(sources.runs.get().is_none());
    assert!(sources.runs().is_empty());
    assert!(sources.runs.get().is_some());
}
