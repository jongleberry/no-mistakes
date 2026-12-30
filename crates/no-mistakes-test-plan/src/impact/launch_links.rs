use super::{parse_entrypoint, ImpactArgs, Path, PathBuf};

/// A queried file may be one that no longer exists, so it is a candidate too.
pub(super) fn add(
    root: &Path,
    args: &ImpactArgs,
    impact_graph: &mut no_mistakes_core::tests::impact_graph::ImpactGraph,
) {
    let queried = args.entrypoints.iter().enumerate().map(|(index, raw)| {
        let structured = args.entrypoint_symbols.get(index).cloned().flatten();
        let file = match structured {
            Some(_) => PathBuf::from(raw),
            None => parse_entrypoint(raw).0,
        };
        no_mistakes_core::codebase::ts_resolver::normalize_path(&no_mistakes_core::config::resolve(
            root, &file,
        ))
    });
    let files = impact_graph.visible_files.iter().cloned().chain(queried);
    let files = files.collect::<std::collections::BTreeSet<_>>();
    impact_graph
        .graph
        .link_unreadable_launches(files.iter().map(PathBuf::as_path));
    impact_graph.graph.link_name_gaps();
    impact_graph.graph.link_route_gaps();
}

#[cfg(test)]
#[path = "launch_links_tests.rs"]
mod launch_links_tests;
