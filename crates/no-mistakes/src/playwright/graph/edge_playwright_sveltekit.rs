use super::{Edge, EdgeKind, NodeId, PathInterner};
use crate::codebase::playwright_hooks::PlaywrightNavigations;
use crate::playwright::analysis::types::Edge as PlaywrightEdge;
use crate::playwright::sveltekit::DetectedSvelteKitApp;
use no_mistakes_invocation::RepoPath;
use no_mistakes_playwright::sveltekit;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[expect(clippy::too_many_arguments, reason = "Borrowed graph pass inputs")]
pub(super) fn finish_route_edges(
    root: &Path,
    frontend_root: &Path,
    all_files: &HashSet<PathBuf>,
    intercepted: &super::playwright_route_layouts::InterceptedByOwner<'_>,
    kit_app: Option<&DetectedSvelteKitApp>,
    test_edges: &[PlaywrightEdge],
    navigations: &PlaywrightNavigations,
    interner: &PathInterner,
) -> Vec<Edge> {
    let opened = opened_pairs(root, test_edges, all_files);
    let mut edges = super::playwright_route_layouts::route_and_layout_edges(
        &opened,
        frontend_root,
        all_files,
        intercepted,
        interner,
        kit_app,
    );
    if let Some(kit) = kit_app {
        edges.extend(extra_edges(
            root,
            kit,
            all_files,
            &opened,
            test_edges,
            navigations,
            interner,
        ));
    }
    edges
}

fn opened_pairs(
    root: &Path,
    test_edges: &[PlaywrightEdge],
    all_files: &HashSet<PathBuf>,
) -> Vec<(PathBuf, PathBuf)> {
    test_edges
        .iter()
        .filter_map(|edge| {
            let PlaywrightEdge::Route {
                test_file,
                route_file,
                ..
            } = edge
            else {
                return None;
            };
            let test_file = RepoPath::resolve_os_path(root, test_file.as_str());
            let page_file = RepoPath::resolve_os_path(root, route_file.as_str());
            (all_files.contains(&test_file) && all_files.contains(&page_file))
                .then_some((test_file, page_file))
        })
        .collect()
}

pub(super) fn extra_edges(
    root: &Path,
    kit: &DetectedSvelteKitApp,
    all_files: &HashSet<PathBuf>,
    opened: &[(PathBuf, PathBuf)],
    test_edges: &[PlaywrightEdge],
    navigations: &PlaywrightNavigations,
    interner: &PathInterner,
) -> Vec<Edge> {
    let mut edges = Vec::new();
    let node = |file: &Path| NodeId::file_in(interner, file);
    if kit.routes_unreadable {
        let mut specs: HashSet<PathBuf> = opened.iter().map(|(s, _)| s.clone()).collect();
        for edge in test_edges {
            if let PlaywrightEdge::Route { test_file, .. } = edge {
                specs.insert(RepoPath::resolve_os_path(root, test_file.as_str()));
            }
        }
        for (spec, _) in &navigations.opened {
            specs.insert(spec.clone());
        }
        for unread in &navigations.unread {
            specs.insert(unread.spec.clone());
        }
        let all_vec: Vec<PathBuf> = all_files.iter().cloned().collect();
        let mut targets = sveltekit::collect_all_route_files_under_root(
            &kit.package_root,
            &kit.config,
            &all_vec,
            |p| all_files.contains(p),
        );
        targets.extend(sveltekit::collect_root_hooks_and_params(
            &kit.package_root,
            &kit.config,
            all_files,
        ));
        targets.sort();
        targets.dedup();
        for spec in &specs {
            if !all_files.contains(spec) {
                continue;
            }
            let spec_node = node(spec);
            for target in &targets {
                edges.push((spec_node.clone(), node(target), EdgeKind::RouteTest));
            }
            if let Some(cfg) = &kit.config_path {
                if all_files.contains(cfg) {
                    edges.push((spec_node, node(cfg), EdgeKind::RouteTest));
                }
            }
        }
    } else if kit.config.has_custom_routing() {
        if let Some(cfg) = &kit.config_path {
            if all_files.contains(cfg) {
                let cfg_node = node(cfg);
                for (spec, _) in opened {
                    if all_files.contains(spec) {
                        edges.push((node(spec), cfg_node.clone(), EdgeKind::RouteTest));
                    }
                }
            }
        }
    }
    edges
}

pub(super) fn is_next_page_file(relative: &Path) -> bool {
    let dot_dir = relative
        .parent()
        .into_iter()
        .flat_map(Path::components)
        .any(|c| c.as_os_str().to_str().is_some_and(|n| n.starts_with('.')));
    !dot_dir
        && relative.file_stem().and_then(|s| s.to_str()) == Some("page")
        && relative
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| matches!(ext, "tsx" | "ts" | "jsx" | "js"))
}

pub(super) fn collect_uncertain_suites(
    test_files: &[crate::playwright::analysis::context::DiscoveredTestFile],
    facts: &dyn crate::codebase::dependencies::graph::TsFactLookup,
    navigations: &mut PlaywrightNavigations,
) {
    let policy = no_mistakes_playwright::test_calls::TestPolicy {
        assert_conditional_tests: false,
        allow_skipped_tests: false,
    };
    for spec in test_files {
        if let Some(test) = facts.get_playwright_facts(&spec.path) {
            for usage in test.suite_uses.iter().filter(|u| u.affects(policy)) {
                navigations
                    .uncertain_suites
                    .insert((spec.path.clone(), usage.line, usage.label()));
            }
        }
    }
}

pub(super) fn layout_files(
    page_file: &Path,
    frontend_root: &Path,
    all_files: &HashSet<PathBuf>,
    kit: Option<&DetectedSvelteKitApp>,
) -> Vec<PathBuf> {
    match kit {
        Some(kit) => sveltekit::collect_layout_and_hook_files(
            page_file,
            &kit.routes_dir,
            &kit.package_root,
            &kit.config,
            all_files,
        ),
        None => {
            super::collect_layout_chain_files_from_file_set(page_file, frontend_root, all_files)
        }
    }
}
