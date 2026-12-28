use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/no-single-enqueue-in-loop/fixtures")
        .join(name)
}

#[test]
fn no_single_enqueue_in_loop_check_json_snapshot() {
    let configured = fixture("configured");
    let empty = fixture("empty-targets");
    let same_export = fixture("same-export");
    let sibling_scopes = fixture("sibling-scopes");
    let spellings = fixture("spellings");
    let suppressions = fixture("suppressions");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "no_single_enqueue_in_loop",
        &[
            (
                "configured",
                configured.clone(),
                configured.join(".no-mistakes.yml"),
            ),
            (
                "relative-only",
                fixture("relative-only"),
                fixture("relative-only.yml"),
            ),
            ("empty", empty.clone(), empty.join(".no-mistakes.yml")),
            (
                "same-export",
                same_export.clone(),
                same_export.join(".no-mistakes.yml"),
            ),
            (
                "sibling-scopes",
                sibling_scopes.clone(),
                sibling_scopes.join(".no-mistakes.yml"),
            ),
            (
                "spellings",
                spellings.clone(),
                spellings.join(".no-mistakes.yml"),
            ),
            (
                "suppressions",
                suppressions.clone(),
                suppressions.join(".no-mistakes.yml"),
            ),
        ],
        &[],
        &[],
    );
    let relative = &reports["relative-only"];
    assert_eq!(relative["exitCode"], 1);
    let findings = relative["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["line"], 6);
    assert_eq!(findings[0]["target"], "./src/widgets#enqueueItem");

    assert_eq!(reports["configured"]["exitCode"], 1);
    assert_eq!(reports["same-export"]["exitCode"], 1);
    assert_eq!(reports["sibling-scopes"]["exitCode"], 1);
    assert_eq!(reports["spellings"]["exitCode"], 1);
    assert_eq!(reports["suppressions"]["exitCode"], 1);
    assert_eq!(reports["empty"]["exitCode"], 0);
    assert!(reports["empty"]["report"]["rules"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(!reports["configured"]["report"]["rules"]
        .as_array()
        .unwrap()
        .is_empty());
}

#[test]
fn no_single_enqueue_in_loop_patterns_check_json_snapshot() {
    let root = fixture("pattern-targets");
    let cases = [
        ("scoped", ".no-mistakes.yml", &[13, 14, 17][..]),
        ("mixed", "mixed.yml", &[13, 14, 16, 20][..]),
        ("unscoped", "unscoped.yml", &[13, 14, 17, 19][..]),
    ];
    let fixtures = cases.map(|(label, config, _)| (label, root.clone(), root.join(config)));
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "no_single_enqueue_in_loop_patterns",
        &fixtures,
        &[],
        &[],
    );

    for (label, _, expected) in cases {
        assert_eq!(reports[label]["exitCode"], 1);
        let findings = reports[label]["report"]["rules"].as_array().unwrap();
        let mut lines = findings
            .iter()
            .map(|finding| {
                assert_eq!(finding["file"], "src/publish.ts");
                finding["line"].as_u64().unwrap()
            })
            .collect::<Vec<_>>();
        lines.sort_unstable();
        assert_eq!(lines, expected, "{label}: {findings:#?}");
    }
}

#[test]
fn no_single_enqueue_in_loop_inherited_receivers_check_json_snapshot() {
    let root = fixture("inherited-receivers");
    let cases = [
        (
            "direct_with_pattern",
            root.clone(),
            root.join(".no-mistakes.yml"),
        ),
        ("barrel", root.clone(), root.join("barrel.yml")),
    ];
    crate::check_json_snapshot::assert_saved_fixture(
        "enqueue_inherited_receivers_combined",
        &cases,
    );
    crate::check_json_snapshot::assert_saved_fixture_with_env_and_args(
        "enqueue_inherited_receivers_queue_only",
        &cases,
        &[],
        &["--skip", "forbidden-calls"],
    );
}

fn chunk_review_fixture() -> PathBuf {
    crate::check_json_snapshot::rules_path(
        "query-reached-per-item",
        "bounded-shapes",
        "chunk-review-controls",
    )
}

#[test]
fn chunk_review_check_json_snapshot() {
    let root = chunk_review_fixture();
    let config = root.join(".no-mistakes.yml");
    crate::check_json_snapshot::assert_saved_fixture(
        "chunk_review",
        &[("combined", root.clone(), config.clone())],
    );
    crate::check_json_snapshot::assert_saved_fixture_with_env_and_args(
        "chunk_review_queue_only",
        &[("queue_only", root, config)],
        &[],
        &["--skip", "query-reached-per-item"],
    );
}

#[test]
fn chunk_review_mapper_work_requires_query_rule() {
    let cli = env!("CARGO_BIN_EXE_no-mistakes");
    let root = chunk_review_fixture();
    for (selection, demand_walks, semantic_builds) in [
        (&[][..], 1, 1),
        (&["--skip", "query-reached-per-item"][..], 0, 0),
    ] {
        let output = std::process::Command::new(cli)
            .env("CARGO_BIN_EXE_no-mistakes", cli)
            .args([
                "--lock-timeout",
                "0",
                "--jobs",
                "1",
                "--verbose-timings",
                "check",
                "--root",
            ])
            .arg(&root)
            .args(selection)
            .output()
            .unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(1), "{stderr}");
        for (metric, count) in [
            ("ts_facts.chunk_mapper_demand_walks", demand_walks),
            ("ts_facts.chunk_mapper_semantic_builds", semantic_builds),
        ] {
            let prefix = format!("[work] {metric}: ");
            let observed = stderr
                .lines()
                .find_map(|line| line.strip_prefix(&prefix))
                .map_or(0, |value| value.parse::<u64>().unwrap());
            assert_eq!(
                observed, count,
                "{metric}, selection={selection:?}: {stderr}"
            );
        }
    }
}

#[test]
fn chunk_escape_check_json_snapshot() {
    let root = crate::check_json_snapshot::rules_path(
        "query-reached-per-item",
        "bounded-shapes",
        "chunk-escape-controls",
    );
    let config = root.join(".no-mistakes.yml");
    crate::check_json_snapshot::assert_saved_fixture(
        "chunk_escapes",
        &[("combined", root, config)],
    );
}

#[test]
fn chunk_barrel_alias_check_json_snapshot() {
    let root = crate::check_json_snapshot::rules_path(
        "query-reached-per-item",
        "bounded-shapes",
        "chunk-barrel-alias",
    );
    let config = root.join(".no-mistakes.yml");
    crate::check_json_snapshot::assert_saved_fixture(
        "chunk_barrel_alias",
        &[("combined", root.clone(), config.clone())],
    );
    crate::check_json_snapshot::assert_saved_fixture_with_env_and_args(
        "chunk_barrel_alias_queue_only",
        &[("queue_only", root, config)],
        &[],
        &["--skip", "query-reached-per-item"],
    );
}

#[test]
fn chunk_tag_and_mapper_check_json_snapshot() {
    let root = crate::check_json_snapshot::rules_path(
        "query-reached-per-item",
        "bounded-shapes",
        "chunk-tag-and-mapper",
    );
    let config = root.join(".no-mistakes.yml");
    crate::check_json_snapshot::assert_saved_fixture(
        "chunk_tag_and_mapper",
        &[("enabled", root, config)],
    );
}

#[test]
fn chunk_shadow_check_json_snapshot() {
    let root = crate::check_json_snapshot::rules_path(
        "query-reached-per-item",
        "bounded-shapes",
        "chunk-shadow",
    );
    let config = root.join(".no-mistakes.yml");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "chunk_shadow",
        &[("default", root, config)],
        &[],
        &[],
    );
    assert_eq!(reports["default"]["exitCode"], 1);
    let mut lines: Vec<_> = reports["default"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect();
    lines.sort_unstable();
    assert_eq!(lines, [32, 44, 67, 78, 88, 112, 121]);
}
