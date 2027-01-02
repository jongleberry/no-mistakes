use super::{fixture_path, run_json};
use serde_json::{json, Value};

fn query(args: &[&str]) -> Value {
    let root = fixture_path("caller-paths");
    let mut query = args.to_vec();
    query.extend(["--root", root.to_str().unwrap(), "--json"]);
    let (code, report) = run_json(&query);
    assert_eq!(code, 0, "{report}");
    report
}

#[test]
fn caller_paths_select_the_importer_for_named_and_namespace_calls() {
    for (module, caller) in [
        ("lib/ink.ts", "consumer/use.ts"),
        ("other/ink.ts", "other/use.ts"),
    ] {
        let calls = query(&["call-sites", module, "dye"]);
        let sites = calls["callSites"].as_array().unwrap();
        assert_eq!(sites.len(), 2, "{calls}");
        for (site, line) in sites.iter().zip([5, 6]) {
            assert_eq!(site["file"], caller);
            assert_eq!(site["line"], line);
            assert_eq!(site["args"], json!(["number"]));
        }
        let impact = query(&[
            "symbols",
            module,
            "--mode",
            "signature-impact",
            "--symbol",
            "dye",
        ]);
        let callers = impact["productionCallers"].as_array().unwrap();
        assert_eq!(callers.len(), 1, "{impact}");
        assert_eq!(callers[0]["file"], caller);
    }
    let forced = query(&[
        "call-sites",
        "lib/ink.ts",
        "dye",
        "--tsconfig",
        "tsconfig.json",
    ]);
    assert_eq!(forced["callSites"], json!([]));
}

#[test]
fn caller_paths_flag_only_unexpanded_wildcards() {
    let report = query(&["symbols", "lib/index.ts"]);
    let rows = &report["files"][0]["exports"];
    assert_eq!(rows[0]["name"], "*");
    assert_eq!(rows[0]["reExport"]["resolved"], "lib/ink.ts");
    assert_eq!(rows[0]["reExport"]["namesNotListed"], true);
    for row in [&rows[1], &rows[2]] {
        assert!(row["reExport"].get("namesNotListed").is_none());
    }
}

#[test]
fn caller_paths_explain_the_star_once_in_readable_formats() {
    let root = fixture_path("caller-paths");
    for format in ["human", "md"] {
        let output = crate::common::run(&[
            "symbols",
            "--root",
            root.to_str().unwrap(),
            "lib/index.ts",
            "--format",
            format,
        ]);
        assert!(output.status.success());
        let text = crate::common::stdout(&output);
        assert_eq!(
            text.matches("individual names not listed").count(),
            1,
            "{text}"
        );
    }
}
