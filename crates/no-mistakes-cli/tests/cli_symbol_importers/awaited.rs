use super::query_in;

#[test]
fn awaited_import_calls_use_the_lexical_binding() {
    let query = |args: &[&str]| query_in("awaited-import", args);
    let sites = query(&["call-sites", "source.ts", "shade"]);
    let calls = sites["callSites"].as_array().unwrap();
    let actual: Vec<_> = calls
        .iter()
        .map(|call| {
            assert_eq!(call["file"], "consumer.ts");
            (
                call["line"].as_u64().unwrap(),
                call["caller"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(actual, [(4, "run"), (12, "renamed"), (17, "namespace")]);

    let impact = query(&[
        "symbols",
        "source.ts",
        "--mode",
        "signature-impact",
        "--symbol",
        "shade",
    ]);
    let mut callers: Vec<_> = impact["productionCallers"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["symbol"].as_str())
        .collect();
    callers.sort_unstable();
    assert_eq!(callers, ["namespace", "renamed", "run"]);
}

#[test]
fn wrapped_awaited_imports_resolve_only_literal_specifiers() {
    let sites = query_in("awaited-construct", &["call-sites", "source.ts", "shade"]);
    let callers: Vec<_> = sites["callSites"]
        .as_array()
        .unwrap()
        .iter()
        .map(|site| site["caller"].as_str().unwrap())
        .collect();
    assert_eq!(callers, ["asserted", "grouped"]);
}
