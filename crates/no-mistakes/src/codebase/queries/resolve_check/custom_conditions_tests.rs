use super::{
    batch_report_from_prepared_facts, compute, compute_many, PreparedResolveCheckResolution,
    ResolveCheckArgs, Status,
};
use crate::codebase::dependencies::{Direction, TraverseArgs};
use crate::codebase::queries::exports_of::{self, ExportsOfArgs};
use crate::codebase::queries::shared::resolve_targets;
use crate::codebase::ts_resolver::normalize_path;
use clap::Parser;
use std::path::PathBuf;

fn fixture_root() -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/resolve-custom-conditions/fixture"),
    )
}

fn status_str(status: Status) -> &'static str {
    match status {
        Status::Resolved => "resolved",
        Status::Unresolved => "unresolved",
        Status::External => "external",
        Status::Unknown => "unknown",
        Status::Ignored => "ignored",
    }
}

fn row_summary(
    report: &super::ResolveCheckReport,
) -> Vec<(&str, &str, &'static str, Option<&str>)> {
    report
        .imports
        .iter()
        .map(|row| {
            (
                row.specifier.as_str(),
                row.kind,
                status_str(row.status),
                row.resolved.as_deref(),
            )
        })
        .collect()
}

fn assert_rows(
    file: &str,
    tsconfig: Option<&str>,
    expected_all_resolve: bool,
    expected: &[(&str, &str, &str, Option<&str>)],
) {
    let root = fixture_root();
    let args = ResolveCheckArgs {
        files: vec![PathBuf::from(file)],
        root: Some(root.clone()),
        tsconfig: tsconfig.map(PathBuf::from),
        format: None,
        json: false,
    };
    let standalone = compute(&args).unwrap_or_else(|err| panic!("{file}: {err:#}"));
    assert_eq!(standalone.all_resolve, expected_all_resolve, "{file}");
    assert_eq!(row_summary(&standalone).as_slice(), expected, "{file}");

    let target = resolve_targets(&args.files, Some(&root), args.tsconfig.as_deref())
        .unwrap()
        .remove(0);
    let facts = crate::codebase::queries::reverse::collect_target_import_facts(
        &target,
        std::slice::from_ref(&target),
    );
    let explicit_tsconfig = tsconfig.map(|rel| root.join(rel));
    let prepared = batch_report_from_prepared_facts(
        &root,
        [target.abs_file.clone()],
        &facts,
        PreparedResolveCheckResolution {
            visible: target.visible_files(),
            source_store: &target.sources,
            explicit_tsconfig: explicit_tsconfig.as_deref(),
            session: &target.session,
            workspace: &target.session.workspace(&root),
        },
    )
    .unwrap();
    let prepared_json = serde_json::to_value(&prepared).unwrap();
    let prepared_row = prepared_json["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["file"] == file)
        .expect("prepared report row");
    assert_eq!(
        prepared_row["allResolve"], expected_all_resolve,
        "prepared {file}"
    );
    let prepared_summary: Vec<(&str, &str, &str, Option<&str>)> = prepared_row["imports"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            (
                row["specifier"].as_str().unwrap(),
                row["kind"].as_str().unwrap(),
                row["status"].as_str().unwrap(),
                row["resolved"].as_str(),
            )
        })
        .collect();
    assert_eq!(prepared_summary.as_slice(), expected, "prepared {file}");
}

#[test]
fn resolve_check_applies_custom_conditions_across_modes_and_overrides() {
    let cases: &[(
        &str,
        Option<&str>,
        bool,
        &[(&str, &str, &str, Option<&str>)],
    )] = &[
        (
            "reader.cts",
            None,
            true,
            &[
                ("reef/tide", "static", "resolved", Some("tide.ts")),
                ("#beacon", "static", "external", None),
            ],
        ),
        (
            "reader.cts",
            Some("tsconfig.no-conditions.json"),
            false,
            &[
                ("reef/tide", "static", "unresolved", None),
                ("#beacon", "static", "unresolved", None),
            ],
        ),
        (
            "packages/kelp/src/use.ts",
            None,
            true,
            &[(
                "kelp/frond",
                "static",
                "resolved",
                Some("packages/kelp/src/frond.ts"),
            )],
        ),
        (
            "inherited/entry.ts",
            None,
            true,
            &[("reef/only-alpha", "static", "resolved", Some("alpha.ts"))],
        ),
        (
            "replaced/entry.ts",
            None,
            false,
            &[
                ("reef/order-ab", "static", "resolved", Some("beta.ts")),
                ("reef/only-beta", "static", "resolved", Some("beta.ts")),
                ("reef/only-alpha", "static", "unresolved", None),
            ],
        ),
        (
            "cleared-null/entry.ts",
            None,
            false,
            &[
                ("reef/order-ab", "static", "resolved", Some("fallback.ts")),
                ("reef/only-alpha", "static", "unresolved", None),
            ],
        ),
        (
            "cleared-empty/entry.ts",
            None,
            false,
            &[
                ("reef/order-ab", "static", "resolved", Some("fallback.ts")),
                ("reef/only-alpha", "static", "unresolved", None),
            ],
        ),
        (
            "extends-array-clear/entry.ts",
            None,
            false,
            &[
                ("reef/order-ab", "static", "resolved", Some("fallback.ts")),
                ("reef/only-alpha", "static", "unresolved", None),
            ],
        ),
        (
            "order/entry.ts",
            None,
            true,
            &[
                ("reef/order-ab", "static", "resolved", Some("alpha.ts")),
                ("reef/order-ba", "static", "resolved", Some("beta.ts")),
                (
                    "reef/default-first",
                    "static",
                    "resolved",
                    Some("fallback.ts"),
                ),
            ],
        ),
        (
            "mode-node16/entry.ts",
            None,
            true,
            &[("reef/only-alpha", "static", "resolved", Some("alpha.ts"))],
        ),
        (
            "mode-implicit-bundler/entry.ts",
            None,
            true,
            &[("reef/only-alpha", "static", "resolved", Some("alpha.ts"))],
        ),
        (
            "mode-node10/entry.ts",
            None,
            false,
            &[
                ("reef/order-ab", "static", "resolved", Some("fallback.ts")),
                ("reef/only-alpha", "static", "unresolved", None),
            ],
        ),
        (
            "mode-node10/entry.ts",
            Some("base-alpha.json"),
            true,
            &[
                ("reef/order-ab", "static", "resolved", Some("alpha.ts")),
                ("reef/only-alpha", "static", "resolved", Some("alpha.ts")),
            ],
        ),
        (
            "mode-classic/entry.ts",
            None,
            false,
            &[("reef/only-alpha", "static", "unresolved", None)],
        ),
        (
            "mode-implicit-amd/entry.ts",
            None,
            false,
            &[("reef/only-alpha", "static", "unresolved", None)],
        ),
        (
            "mode-downgraded/entry.ts",
            None,
            false,
            &[("reef/only-alpha", "static", "unresolved", None)],
        ),
    ];

    for (file, tsconfig, all_resolve, expected) in cases {
        assert_rows(file, *tsconfig, *all_resolve, expected);
    }
}

#[test]
fn resolve_check_batch_keeps_distinct_custom_conditions_isolated() {
    let root = fixture_root();
    let reports = compute_many(&ResolveCheckArgs {
        files: vec![
            PathBuf::from("inherited/entry.ts"),
            PathBuf::from("replaced/entry.ts"),
            PathBuf::from("cleared-null/entry.ts"),
            PathBuf::from("mode-node10/entry.ts"),
        ],
        root: Some(root),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    let by_file = |name: &str| reports.iter().find(|report| report.file == name).unwrap();
    assert!(by_file("inherited/entry.ts").all_resolve);
    assert_eq!(
        by_file("replaced/entry.ts").imports[0].resolved.as_deref(),
        Some("beta.ts")
    );
    assert_eq!(
        by_file("cleared-null/entry.ts").imports[0]
            .resolved
            .as_deref(),
        Some("fallback.ts")
    );
    assert_eq!(
        by_file("mode-node10/entry.ts").imports[0]
            .resolved
            .as_deref(),
        Some("fallback.ts")
    );
}

#[test]
fn exports_of_and_dependencies_apply_gated_custom_conditions() {
    let root = fixture_root();
    let exports_with = serde_json::from_str::<serde_json::Value>(
        &exports_of::run_json(ExportsOfArgs {
            file: PathBuf::from("barrel.ts"),
            root: Some(root.clone()),
            tsconfig: None,
            no_importers: true,
            format: None,
            json: true,
        })
        .unwrap(),
    )
    .unwrap();
    assert_eq!(exports_with["exports"][0]["resolved"], "tide.ts");

    let exports_without = serde_json::from_str::<serde_json::Value>(
        &exports_of::run_json(ExportsOfArgs {
            file: PathBuf::from("barrel.ts"),
            root: Some(root.clone()),
            tsconfig: Some(PathBuf::from("tsconfig.no-conditions.json")),
            no_importers: true,
            format: None,
            json: true,
        })
        .unwrap(),
    )
    .unwrap();
    assert!(exports_without["exports"][0].get("resolved").is_none());

    let deps_for = |entry: &str| -> Vec<String> {
        let args = TraverseArgs::try_parse_from([
            "dependencies",
            "--root",
            root.to_str().unwrap(),
            "--depth",
            "1",
            "--json",
            entry,
        ])
        .unwrap();
        let report: serde_json::Value = serde_json::from_str(
            &crate::codebase::dependencies::run_json(args, Direction::Deps).unwrap(),
        )
        .unwrap();
        report["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["path"].as_str().unwrap().to_owned())
            .collect()
    };

    assert_eq!(deps_for("mode-node10/entry.ts"), ["fallback.ts"]);
    assert_eq!(
        deps_for("order/entry.ts"),
        ["alpha.ts", "beta.ts", "fallback.ts"]
    );
}
