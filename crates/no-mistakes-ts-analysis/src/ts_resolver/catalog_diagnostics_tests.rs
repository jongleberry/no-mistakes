use super::catalog_held_tests::{assert_cases, covering, files_below, fixture, read, Problem};
use super::*;
use TsConfigDiagnosticKind::{AmbiguousOwnership, InvalidConfig};

const UNDECIDED: Problem = (AmbiguousOwnership, "");
const BROKEN: Problem = (InvalidConfig, "mid/tsconfig.json");

#[test]
fn an_undecided_solution_directory_is_ambiguous() {
    // No directory above has a config.
    assert_cases(
        "solution-undecided-root",
        &[],
        &[("src/a.test.ts", None, &[UNDECIDED])],
    );
    // A broken workspace config above it ends the walk.
    assert_cases(
        "solution-undecided-blocked",
        &["mid"],
        &[
            // The root config claims this file, but the broken folder cuts it off.
            ("mid/web/src/a.test.ts", None, &[BROKEN, UNDECIDED]),
            // No config claims this one, and the walk stops at the broken folder.
            ("mid/web/scripts/run.mts", None, &[BROKEN, UNDECIDED]),
            // A usable config below the broken folder still decides.
            (
                "mid/app/src/a.test.ts",
                Some("mid/app/tsconfig.json"),
                &[BROKEN],
            ),
        ],
    );
}

#[test]
fn an_undecided_directory_below_a_usable_config_reports_like_the_legacy_catalog() {
    let name = "solution-undecided-workspace";
    let claimed = "web/src/a.test.ts";
    let unclaimed = "web/scripts/run.mts";
    let config = Some("tsconfig.json");
    // `web` is a workspace package. Its files keep the root aliases, but only
    // one that the root config claims stays silent.
    assert_cases(
        name,
        &["web"],
        &[(claimed, config, &[]), (unclaimed, config, &[UNDECIDED])],
    );
    let root = fixture(name);
    let roots = [root.clone(), root.join("web")];
    let legacy = TsConfigCatalog::from_visible(&root, &roots, &files_below(&root));
    assert_eq!(
        read(&legacy, &root, claimed),
        (config.map(str::to_string), vec![])
    );
    assert_eq!(
        read(&legacy, &root, unclaimed),
        (None, vec![(AmbiguousOwnership, String::new())])
    );
    // The legacy catalog never loads a folder that only the scan finds.
    assert_cases(
        name,
        &[],
        &[(claimed, config, &[]), (unclaimed, config, &[])],
    );
}

#[test]
fn an_ambiguity_found_while_preparing_waits_for_a_report_that_reads_the_file() {
    let root = fixture("solution-undecided-nested");
    let catalog = covering(&root, &[]);
    catalog.provenance_for(&root.join("web/vitest.config.mts"));
    assert_eq!(catalog.diagnostics().len(), 1);
    assert_eq!(catalog.request_diagnostics(), []);
    assert_eq!(
        read(&catalog, &root, "web/vitest.config.mts").1,
        [(AmbiguousOwnership, String::new())]
    );
}

#[test]
fn a_report_names_the_same_ambiguities_whether_it_built_the_graph_or_not() {
    let root = fixture("solution-undecided-blocked");
    let unrelated = root.join("src/root.ts");
    let undecided = root.join("mid/web/src/a.test.ts");
    let found = |catalog: &TsConfigCatalog, read: &Path, builds_graph: bool| {
        let graph = catalog.ambiguities([unrelated.as_path(), undecided.as_path()]);
        let ((), found) = catalog.isolate_runtime_diagnostics(|| {
            if builds_graph {
                catalog.provenance_for(&undecided);
            }
            catalog.scope_ambiguities(&graph, &catalog.ambiguities([read]));
        });
        found.len()
    };
    let scanned = covering(&root, &["mid"]);
    let rooted = covering(&root, &["mid", "mid/web"]);
    for builds_graph in [true, false] {
        assert_eq!(found(&scanned, &unrelated, builds_graph), 0);
        assert_eq!(found(&scanned, &undecided, builds_graph), 1);
        // A rooted folder reports to every query, as in the legacy catalog.
        assert_eq!(found(&rooted, &unrelated, builds_graph), 1);
    }
}

#[test]
fn several_covering_configs_are_ambiguous_only_when_none_is_chosen() {
    let web = ("web/src/a.ts", Some("web/tsconfig.json"), &[] as &[Problem]);
    // The two configs of `lib` declare different aliases, and its
    // `tsconfig.json` none, so neither can be chosen.
    let lib = (
        "lib/src/b.ts",
        Some("tsconfig.json"),
        &[UNDECIDED] as &[Problem],
    );
    assert_cases("scan-overlap", &[], &[web, lib]);
    // A workspace package follows the same rule.
    assert_cases("scan-overlap", &["web"], &[web, lib]);
}

#[test]
fn the_problems_behind_some_files_do_not_depend_on_what_was_read_before() {
    let root = fixture("solution-undecided-blocked");
    let catalog = covering(&root, &[]);
    let undecided = root.join("mid/web/src/a.test.ts");
    catalog.provenance_for(&undecided);
    assert_eq!(catalog.diagnostics_for(&[]), []);
    assert_eq!(catalog.diagnostics_for(&[&root.join("src/root.ts")]), []);
    let kinds = catalog
        .diagnostics_for(&[&undecided])
        .iter()
        .map(|diagnostic| diagnostic.kind)
        .collect::<Vec<_>>();
    assert!(kinds.contains(&InvalidConfig), "{kinds:?}");
}

thread_local! {
    pub(super) static SELECTIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[test]
fn repeated_owner_queries_reuse_only_unambiguous_selections() {
    let root = fixture("scan-overlap");
    let catalog = covering(&root, &[]);
    let web = root.join("web/src/a.ts");
    let lib = root.join("lib/src/b.ts");
    let outside = fixture("solution-undecided-root").join("src/a.test.ts");
    SELECTIONS.set(0);
    let owner = catalog.silent_selection(&web).unwrap();
    assert_eq!(catalog.selection(&web), Some(owner));
    assert_eq!(SELECTIONS.get(), 1);
    assert_eq!(catalog.silent_selection(&outside), None);
    assert_eq!(catalog.selection(&outside), None);
    assert_eq!(SELECTIONS.get(), 2);

    // The fallback owner is usable, but the competing aliases still matter.
    assert!(catalog.silent_selection(&lib).is_some());
    assert!(!catalog.selections.contains_key(&lib));
    assert_eq!(
        read(&catalog, &root, "lib/src/b.ts").1,
        [(AmbiguousOwnership, String::new())]
    );
}
