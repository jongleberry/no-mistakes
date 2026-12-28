use super::{compare_graph_reports, nested_discovery};

// Keep the two diagnostic witnesses together since nextest runs each test in
// its own process. Other groups only need to compare their reports.
const DIAGNOSTIC_PROJECTS: &[&str] = &["scan-overlap", "invalid-nested"];

#[test]
fn graph_parity_diagnostic_kinds() {
    let problems = compare_graph_reports(DIAGNOSTIC_PROJECTS);
    assert!(problems.contains("ambiguous-ownership"), "{problems:?}");
    assert!(problems.contains("invalid-config"), "{problems:?}");
}

// Generate the inventory check from the same groups as the tests so a new
// fixture cannot silently miss parity coverage.
macro_rules! graph_parity_groups {
    ($($test:ident => [$($project:literal),+ $(,)?]),+ $(,)?) => {
        $(
            #[test]
            fn $test() {
                compare_graph_reports(&[$($project),+]);
            }
        )+

        #[test]
        fn graph_parity_covers_every_project() {
            let mut covered = DIAGNOSTIC_PROJECTS.to_vec();
            $(covered.extend([$($project),+]);)+
            covered.sort_unstable();
            let mut discovered = std::fs::read_dir(nested_discovery("")).unwrap()
                .map(|entry| entry.unwrap())
                .filter(|entry| entry.file_type().unwrap().is_dir())
                .map(|entry| entry.file_name().into_string().unwrap())
                .collect::<Vec<_>>();
            discovered.sort_unstable();
            assert_eq!(covered, discovered);
        }
    };
}

graph_parity_groups! {
    graph_parity_ownership => [
        "ambient-ownership",
        "ambiguous-references",
        "covering-beats-nearest-uncovered",
        "restrictive-ownership",
    ],
    graph_parity_fallback => [
        "coverage-fallback",
        "no-covering-config",
    ],
    graph_parity_extends => [
        "cross-directory-include",
        "extends-package",
        "extends-root",
    ],
    graph_parity_invalid => [
        "invalid-nested-extends",
        "invalid-workspace",
    ],
    graph_parity_javascript => [
        "js-allow",
        "js-default",
        "jsconfig",
        "nested-without-paths",
    ],
    graph_parity_config_use => [
        "scan-config-use",
    ],
    graph_parity_references => [
        "scan-broken-reference",
        "scan-invalid-reference",
    ],
    graph_parity_reference_order => [
        "scan-reference-order",
        "scan-reference-root-sibling",
    ],
    graph_parity_scan => [
        "scan-config-use-injected",
    ],
    graph_parity_package_extends => [
        "scan-package-extends",
        "scan-rooted-overlap",
    ],
    graph_parity_aliases => [
        "shadowed-alias",
        "sibling-alias",
    ],
    graph_parity_different_siblings => [
        "solution-aliases-different-siblings",
        "solution-aliases-different-siblings-clean",
    ],
    graph_parity_primary => [
        "solution-aliases-in-primary",
        "solution-aliases-in-primary-clean",
    ],
    graph_parity_base_urls => [
        "solution-base-url-in-primary",
        "solution-base-url-shared-siblings",
    ],
    graph_parity_siblings => [
        "solution-aliases-shared-siblings",
        "solution-aliases-shared-siblings-clean",
    ],
    graph_parity_solutions => [
        "solution-no-aliases-in-directory",
        "solution-no-aliases-in-directory-clean",
    ],
    graph_parity_solution_roots => [
        "solution-references",
        "solution-root-legacy",
    ],
    graph_parity_undecided => [
        "solution-undecided-blocked",
    ],
    graph_parity_undecided_nested => [
        "solution-undecided-nested",
        "solution-undecided-reached",
    ],
    graph_parity_workspace => [
        "issue",
        "solution-undecided-root",
        "solution-undecided-workspace",
    ],
    graph_parity_packages => [
        "workspace-package",
        "two-levels",
    ],
    graph_parity_uncovered => [
        "uncovered-exclude-tests",
        "uncovered-include-src",
        "uncovered-js-no-allow",
        "uncovered-nested-excludes-tests",
    ],
}
