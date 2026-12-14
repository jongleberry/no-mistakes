use no_mistakes_rules_quality::duplication::CompiledDuplicationOptions;
use serde_json::Value;

#[test]
fn default_and_folder_similarity_respect_detector_floor() {
    let cases: Value = serde_json::from_str(include_str!(
        "../../../../fixtures/metrics/duplication/similarity-options.json"
    ))
    .unwrap();
    for name in ["belowFloor", "folderBelowFloor"] {
        let options = serde_json::from_value(cases[name].clone()).unwrap();
        let Err(error) = CompiledDuplicationOptions::compile(options) else {
            panic!("accepted unsupported similarity in {name}");
        };
        assert_eq!(
            error.to_string(),
            "duplication minSimilarity must be between 0.5 and 1, inclusive"
        );
    }

    let options = serde_json::from_value(cases["inclusiveFloor"].clone()).unwrap();
    let compiled = CompiledDuplicationOptions::compile(options).unwrap();
    for path in ["src/file.ts", "other/file.ts"] {
        assert_eq!(compiled.threshold_for(path).min_similarity, 0.5);
    }
}

#[test]
fn rejects_invalid_limits_and_baseline_configuration() {
    let cases: Value = serde_json::from_str(include_str!(
        "../../../../fixtures/metrics/duplication/invalid-options.json"
    ))
    .unwrap();
    for (name, diagnostic) in [
        ("zeroLines", "minLines"),
        ("zeroTokens", "minTokens"),
        ("emptyFolderPaths", "threshold paths"),
        ("outsideBaseline", "baselineFile"),
        ("invalidException", "baseline entry"),
        (
            "repeatedException",
            "duplicate duplication baseline exception",
        ),
    ] {
        let options = serde_json::from_value(cases[name].clone()).unwrap();
        let Err(error) = CompiledDuplicationOptions::compile(options) else {
            panic!("accepted invalid configuration {name}");
        };
        assert!(error.to_string().contains(diagnostic), "{name}: {error:#}");
    }
}
