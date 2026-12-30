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

mod cases;
mod malformed_cases;

type ExpectedRow<'a> = (&'a str, &'a str, &'a str, Option<&'a str>);
type RowCase<'a> = (&'a str, Option<&'a str>, bool, &'a [ExpectedRow<'a>]);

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
        Status::Unknown | Status::UnknownAlias => "unknown",
        Status::Ignored => "ignored",
    }
}

fn row_summary(report: &super::ResolveCheckReport) -> Vec<ExpectedRow<'_>> {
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

fn assert_rows(case: RowCase<'_>) {
    assert_rows_in(fixture_root(), case);
}

#[test]
fn module_suffixes_match_in_standalone_and_prepared_reports() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tsconfig/module-suffixes"),
    );
    assert_rows_in(
        root.clone(),
        (
            "view.test.ts",
            None,
            true,
            &[
                ("./Button", "static", "resolved", Some("Button.ios.tsx")),
                ("./card", "static", "resolved", Some("card/index.native.ts")),
            ],
        ),
    );
    assert_rows_in(
        root,
        (
            "view.test.ts",
            Some("android.json"),
            false,
            &[
                ("./Button", "static", "resolved", Some("Button.android.tsx")),
                ("./card", "static", "unresolved", None),
            ],
        ),
    );
}

fn assert_rows_in(root: PathBuf, case: RowCase<'_>) {
    let (file, tsconfig, expected_all_resolve, expected) = case;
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
    let prepared_summary: Vec<ExpectedRow<'_>> = prepared_row["imports"]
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
        None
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

    assert_eq!(deps_for("mode-node10/entry.ts"), Vec::<String>::new());
    assert_eq!(
        deps_for("order/entry.ts"),
        ["alpha.ts", "beta.ts", "fallback.ts"]
    );
}
