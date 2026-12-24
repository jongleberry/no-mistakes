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
fn a_dependency_report_keeps_only_the_scanned_ambiguities_of_files_it_read() {
    let root = fixture("solution-undecided-blocked");
    let unrelated = root.join("src/root.ts");
    let undecided = root.join("mid/web/src/a.test.ts");
    let found = |catalog: &TsConfigCatalog, read: &Path| {
        let ((), found) = catalog.isolate_runtime_diagnostics(|| {
            catalog.provenance_for(&undecided);
            catalog.scope_scanned_ambiguities([read]);
        });
        found.len()
    };
    let scanned = covering(&root, &["mid"]);
    assert_eq!(found(&scanned, &unrelated), 0);
    assert_eq!(found(&scanned, &undecided), 1);
    // A rooted folder reports to every query, as in the legacy catalog.
    let rooted = covering(&root, &["mid", "mid/web"]);
    assert_eq!(found(&rooted, &unrelated), 1);
}
