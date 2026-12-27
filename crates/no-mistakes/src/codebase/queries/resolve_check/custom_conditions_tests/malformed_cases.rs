use super::{assert_rows, fixture_root};
use crate::codebase::dependencies::{Direction, TraverseArgs};
use crate::codebase::queries::exports_of::{self, ExportsOfArgs};
use clap::Parser;
use std::path::PathBuf;

const MALFORMED_DIRS: &[&str] = &[
    "malformed/string-bundler",
    "malformed/string-node10",
    "malformed/list-bundler",
    "malformed/list-node10",
    "malformed/object-bundler",
    "malformed/object-node10",
    "malformed/extends-bundler",
    "malformed/extends-node10",
    "malformed/child-overrides-valid",
];

fn exports_resolved(barrel: &str, tsconfig: Option<&str>) -> Vec<(&'static str, Option<String>)> {
    let report: serde_json::Value = serde_json::from_str(
        &exports_of::run_json(ExportsOfArgs {
            file: PathBuf::from(barrel),
            root: Some(fixture_root()),
            tsconfig: tsconfig.map(PathBuf::from),
            no_importers: true,
            format: None,
            json: true,
        })
        .unwrap(),
    )
    .unwrap();
    let rows = report["exports"].as_array().unwrap();
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let name = match row["name"].as_str().unwrap() {
            "tide" => "tide",
            "tag" => "tag",
            other => panic!("unexpected export {other}"),
        };
        out.push((name, row["resolved"].as_str().map(str::to_owned)));
    }
    out
}

fn deps_report(entry: &str, tsconfig: Option<&str>) -> (Vec<String>, Vec<serde_json::Value>) {
    let root = fixture_root();
    let mut command = vec!["dependencies", "--root", root.to_str().unwrap()];
    if let Some(config) = tsconfig {
        command.push("--tsconfig");
        command.push(config);
    }
    command.extend(["--depth", "1", "--json", entry]);
    let args = TraverseArgs::try_parse_from(command).unwrap();
    let report: serde_json::Value = serde_json::from_str(
        &crate::codebase::dependencies::run_json(args, Direction::Deps).unwrap(),
    )
    .unwrap();
    let files = report["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["path"].as_str().unwrap().to_owned())
        .collect();
    let diagnostics = report["diagnostics"].as_array().unwrap().clone();
    (files, diagnostics)
}

#[test]
fn malformed_custom_conditions_keep_paths_and_treat_conditions_as_unset() {
    for dir in MALFORMED_DIRS {
        let config = format!("{dir}/tsconfig.json");
        let entry = format!("{dir}/entry.ts");
        let broken = format!("{dir}/broken-alias.ts");
        let barrel = format!("{dir}/barrel.ts");

        for tsconfig in [None, Some(config.as_str())] {
            assert_rows((
                &entry,
                tsconfig,
                true,
                &[
                    ("@alias/tide", "static", "resolved", Some("tide.ts")),
                    ("reef/order-ab", "static", "resolved", Some("fallback.ts")),
                ],
            ));
            assert_rows((
                &broken,
                tsconfig,
                false,
                &[("@alias/missing", "static", "unresolved", None)],
            ));
            assert_eq!(
                exports_resolved(&barrel, tsconfig),
                [
                    ("tide", Some("tide.ts".to_owned())),
                    ("tag", Some("fallback.ts".to_owned())),
                ],
                "{dir} tsconfig={tsconfig:?}"
            );
            let (files, diagnostics) = deps_report(&entry, tsconfig);
            assert_eq!(
                files,
                ["fallback.ts", "tide.ts"],
                "{dir} tsconfig={tsconfig:?}"
            );
            assert!(
                diagnostics.is_empty(),
                "{dir} tsconfig={tsconfig:?}: {diagnostics:?}"
            );
        }
    }

    assert_rows((
        "reader.cts",
        Some("tsconfig.invalid-conditions.json"),
        false,
        &[
            ("reef/tide", "static", "unresolved", None),
            ("#beacon", "static", "unresolved", None),
            ("reef/tide", "type", "unresolved", None),
            ("reef/tide-types", "type", "unresolved", None),
            ("reef/tide-types", "require", "unresolved", None),
            ("#beacon", "type", "unresolved", None),
        ],
    ));
}
