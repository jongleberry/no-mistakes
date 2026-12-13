use super::{check, fixture};
use serde_json::{json, Value};

#[test]
fn baseline_ratchet_preserves_shape_grouping_and_scopes_same_line_exemptions() {
    let root = fixture("stable-source-identity");
    let (status, with_baseline) = check(&root, &["--include-sql-verdicts"]);
    assert_eq!(status, 1, "{with_baseline}");
    let (_, without_baseline) = check(
        &root,
        &["--config", "without-baseline.yml", "--include-sql-verdicts"],
    );

    let shape_advisories = |report: &Value| {
        report["advisories"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|item| item["rule"] == "postgres-sql-shape-policy")
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(
        shape_advisories(&with_baseline),
        shape_advisories(&without_baseline),
        "public shape advisory grouping must match with baseline enabled or disabled"
    );
    assert_eq!(shape_advisories(&with_baseline).len(), 2, "{with_baseline}");

    let shape_verdicts = |report: &Value| {
        report["sqlVerdicts"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|item| item["rule"] == "postgres-sql-shape-policy")
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(
        shape_verdicts(&with_baseline),
        shape_verdicts(&without_baseline),
        "public sqlVerdicts spans must match with baseline enabled or disabled"
    );

    let baseline = &with_baseline["baselineRatchet"];
    assert_eq!(
        baseline["counts"]["advisory:postgres-sql-shape-policy"],
        json!({"new": 4, "baselined": 0, "exempted": 0, "stale": 0}),
        "{baseline}"
    );
    assert_eq!(
        baseline["counts"]["advisory:postgres-no-offset"],
        json!({"new": 2, "baselined": 0, "exempted": 0, "stale": 0}),
        "{baseline}"
    );
    assert_eq!(
        baseline["counts"]["unanalyzable"],
        json!({"new": 4, "baselined": 0, "exempted": 4, "stale": 0}),
        "{baseline}"
    );

    let lines = |bucket: &str, file: &str| {
        let mut out: Vec<u64> = baseline[bucket]
            .as_array()
            .unwrap()
            .iter()
            .filter(|site| site["file"] == file)
            .map(|site| site["line"].as_u64().unwrap())
            .collect();
        out.sort_unstable();
        out
    };
    assert_eq!(lines("exempted", "src/same-line-exempt.ts"), [5, 6]);
    assert_eq!(lines("new", "src/same-line-exempt.ts"), [5, 6]);
    assert_eq!(lines("exempted", "db/same-line-exempt.sql"), [2, 3]);
    assert_eq!(lines("new", "db/same-line-exempt.sql"), [2, 3]);

    let native_shape_fps: Vec<&str> = baseline["new"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|site| site["file"] == "db/same-line-shape.sql")
        .map(|site| site["fingerprint"].as_str().unwrap())
        .collect();
    assert_eq!(native_shape_fps.len(), 2, "{baseline}");
    assert_ne!(native_shape_fps[0], native_shape_fps[1]);

    let offset_fps: Vec<&str> = baseline["new"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|site| site["file"] == "db/offsets.sql")
        .map(|site| site["fingerprint"].as_str().unwrap())
        .collect();
    assert_eq!(offset_fps.len(), 2, "{baseline}");
    assert_ne!(offset_fps[0], offset_fps[1]);

    // Catalog column subject distinguishes violations on the same unchanged SQL statement.
    let (_, swap_a) = check(&root, &["--config", "column-swap.yml"]);
    let (_, swap_b) = check(&root, &["--config", "column-swap-alt.yml"]);
    let fp_a = swap_a["baselineRatchet"]["new"][0]["fingerprint"]
        .as_str()
        .unwrap();
    let fp_b = swap_b["baselineRatchet"]["new"][0]["fingerprint"]
        .as_str()
        .unwrap();
    assert_ne!(fp_a, fp_b, "{swap_a} vs {swap_b}");

    // Same-line builder alternatives preserve public grouping while keeping both baseline sites.
    let (_, builder_on) = check(
        &root,
        &["--config", "builder.yml", "--include-sql-verdicts"],
    );
    let (_, builder_off) = check(
        &root,
        &[
            "--config",
            "builder-no-baseline.yml",
            "--include-sql-verdicts",
        ],
    );
    assert_eq!(builder_on["advisories"], builder_off["advisories"]);
    assert_eq!(builder_on["sqlVerdicts"], builder_off["sqlVerdicts"]);
    assert_eq!(
        builder_on["baselineRatchet"]["counts"]["advisory:postgres-sql-shape-policy"],
        json!({"new": 2, "baselined": 0, "exempted": 0, "stale": 0}),
        "{builder_on}"
    );
    let builder_fps: Vec<&str> = builder_on["baselineRatchet"]["new"]
        .as_array()
        .unwrap()
        .iter()
        .map(|site| site["fingerprint"].as_str().unwrap())
        .collect();
    assert_eq!(builder_fps.len(), 2, "{builder_on}");
    assert_ne!(builder_fps[0], builder_fps[1], "{builder_on}");
}
