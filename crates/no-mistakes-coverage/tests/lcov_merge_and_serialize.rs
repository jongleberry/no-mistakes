//! Saved-fixture tests and snapshots for LCOV merging and deterministic serialization (#4800 §A20, §B).

mod common;

use common::{pretty_json, read_fixture_bytes};
use no_mistakes_coverage::{
    merge_into, merge_reports, parse_lcov_bytes, parse_lcov_str, to_lcov, to_lcov_minimal,
    BranchKey, CoverageReport, ParseDiagnostic, ParseOptions,
};

fn parse_fixture_report(name: &str) -> CoverageReport {
    let parsed = parse_lcov_bytes(&read_fixture_bytes(name), &ParseOptions::default());
    assert!(
        parsed.diagnostics.is_empty(),
        "unexpected diagnostics for {name}: {:?}",
        parsed.diagnostics
    );
    parsed.report
}

#[test]
fn merges_da_records_with_differing_optional_checksums() {
    let a = parse_fixture_report("da_optional_checksum/shard_a.lcov");
    let b = parse_fixture_report("da_optional_checksum/shard_b.lcov");
    let merged = merge_reports([&a, &b]);
    assert_eq!(merged.files["src/checksum.ts"].lines[&1], 5);
    assert_eq!(merged.files["src/checksum.ts"].lines[&2], 4);
    insta::assert_snapshot!("merge_da_optional_checksum", pretty_json(&merged));
}

#[test]
fn merges_sections_with_different_tn_names() {
    let unit = parse_fixture_report("merge_different_tn/shard_unit.lcov");
    let e2e = parse_fixture_report("merge_different_tn/shard_e2e.lcov");
    let merged = merge_reports([&unit, &e2e]);
    assert_eq!(merged.len(), 1);
    let cov = &merged.files["src/a.ts"];
    assert_eq!(cov.lines[&1], 5);
    assert_eq!(cov.functions["foo"].hits, 5);
    assert_eq!(cov.branches[&BranchKey::new(3, "0", "0")], 5);
    insta::assert_snapshot!("merge_different_tn", pretty_json(&merged));
}

#[test]
fn merges_disjoint_shards_and_saturates_hit_overflow() {
    let a = parse_fixture_report("merge_shards/shard_a.lcov");
    let b = parse_fixture_report("merge_shards/shard_b.lcov");
    let merged_ab = merge_reports([&a, &b]);
    assert_eq!(merged_ab.len(), 3);
    insta::assert_snapshot!("merge_shards_ab", pretty_json(&merged_ab));

    let overflow = parse_fixture_report("merge_shards/shard_overflow.lcov");
    let saturated = merge_reports([&merged_ab, &overflow]);
    let shared = &saturated.files["src/shared.ts"];
    assert_eq!(shared.lines[&1], u64::MAX);
    assert_eq!(shared.functions["fnA"].hits, u64::MAX);
    assert_eq!(shared.branches[&BranchKey::new(1, "0", "0")], u64::MAX);
    insta::assert_snapshot!("merge_shards_saturated", pretty_json(&saturated));
}

#[test]
fn keeps_conflicting_fn_definitions_and_backfills_missing_fn_def() {
    let a = parse_fixture_report("merge_fn_line_conflict/shard_a.lcov");
    let b = parse_fixture_report("merge_fn_line_conflict/shard_b.lcov");
    let merged = merge_reports([&a, &b]);
    let fns = &merged.files["src/conflict.ts"].functions;
    assert_eq!(fns["foo"].line, Some(1));
    assert_eq!(fns["foo"].end_line, Some(5));
    assert_eq!(fns["foo"].hits, 5);
    assert_eq!(fns["foo"].alternate_definitions[&9], Some(15));
    assert_eq!(fns["lateDef"].line, Some(20));
    assert_eq!(fns["lateDef"].end_line, Some(30));
    assert_eq!(fns["lateDef"].hits, 5);
    insta::assert_snapshot!("merge_fn_line_conflict", pretty_json(&merged));
}

#[test]
fn merges_empty_and_single_report_inputs() {
    let empty = merge_reports(std::iter::empty::<&CoverageReport>());
    assert!(empty.is_empty());
    assert_eq!(to_lcov(&empty), "");
    assert_eq!(to_lcov_minimal(&empty), "");

    let single = parse_fixture_report("empty_sf_section.lcov");
    let cloned = merge_reports([&single]);
    assert_eq!(cloned, single);
}

#[test]
fn serializes_deterministically_in_full_and_minimal_forms() {
    let report = parse_fixture_report("deterministic_serialization.lcov");
    let full = to_lcov(&report);
    let minimal = to_lcov_minimal(&report);
    insta::assert_snapshot!("serialize_full", full);
    insta::assert_snapshot!("serialize_minimal", minimal);

    let reparsed = parse_lcov_str(&full, &ParseOptions::default());
    assert!(reparsed.diagnostics.is_empty());
    assert_eq!(reparsed.report, report);
}

#[test]
fn round_trips_coverage_report_and_branch_keys_through_json() {
    let report = parse_fixture_report("brda_non_numeric_block.lcov");
    let json = serde_json::to_string(&report).expect("serialize report");
    let round_tripped: CoverageReport = serde_json::from_str(&json).expect("deserialize report");
    assert_eq!(round_tripped, report);

    assert!(BranchKey::from_lcov_key("10,0,0").is_some());
    assert!(BranchKey::from_lcov_key("10,0").is_none());
    assert!(BranchKey::from_lcov_key("abc,0,0").is_none());
    assert!(BranchKey::from_lcov_key("10,,0").is_none());
    assert!(BranchKey::from_lcov_key("10,0,").is_none());
    assert_eq!(
        BranchKey::from_lcov_key("10,0,0,extra"),
        Some(BranchKey::new(10, "0", "0,extra"))
    );

    let comma_report = parse_fixture_report("brda_comma_expression.lcov");
    let comma_json = serde_json::to_string(&comma_report).expect("serialize comma branch report");
    let comma_round_tripped: CoverageReport =
        serde_json::from_str(&comma_json).expect("deserialize comma branch report");
    assert_eq!(comma_round_tripped, comma_report);

    let bad_key: Result<BranchKey, _> = serde_json::from_str("\"invalid\"");
    assert!(bad_key.is_err());

    let a = BranchKey::new(1, "02", "0");
    let b = BranchKey::new(1, "2", "0");
    assert!(a < b);
}

#[test]
fn branch_key_ordering_is_total_across_mixed_numeric_and_non_numeric_ids() {
    let k_num_small = BranchKey::new(10, "2", "0");
    let k_num_large = BranchKey::new(10, "10", "0");
    let k_alpha = BranchKey::new(10, "1a", "0");
    assert!(k_num_small < k_num_large);
    assert!(k_num_large < k_alpha);
    assert!(k_num_small < k_alpha);
    assert!(k_alpha > k_num_small);

    let a = parse_fixture_report("brda_mixed_order/order_a.lcov");
    let b = parse_fixture_report("brda_mixed_order/order_b.lcov");
    let expected_keys = vec!["10,2,0", "10,10,0", "10,1a,0"];
    let keys_a: Vec<String> = a.files["src/mixed_order.ts"]
        .branches
        .keys()
        .map(BranchKey::as_lcov_key)
        .collect();
    let keys_b: Vec<String> = b.files["src/mixed_order.ts"]
        .branches
        .keys()
        .map(BranchKey::as_lcov_key)
        .collect();
    assert_eq!(keys_a, expected_keys);
    assert_eq!(keys_b, expected_keys);

    let merged_ab = merge_reports([&a, &b]);
    let merged_ba = merge_reports([&b, &a]);
    assert_eq!(merged_ab, merged_ba);
    let branches = &merged_ab.files["src/mixed_order.ts"].branches;
    assert_eq!(branches.len(), 3);
    assert_eq!(branches[&k_num_small], 8);
    assert_eq!(branches[&k_num_large], 7);
    assert_eq!(branches[&k_alpha], 6);
    assert_eq!(to_lcov(&merged_ab), to_lcov(&merged_ba));
    insta::assert_snapshot!("brda_mixed_order", pretty_json(&merged_ab));
}

#[test]
fn to_lcov_preserves_function_end_lines_including_names_with_commas() {
    let report = parse_fixture_report("fn_end_line_roundtrip.lcov");
    let serialized = to_lcov(&report);
    assert!(serialized.contains("FN:1,5,foo\n"), "{serialized}");
    assert!(
        serialized.contains("FN:10,25,genericFn(a, b)\n"),
        "{serialized}"
    );
    assert!(serialized.contains("FN:30,plain(x, y)\n"), "{serialized}");

    let reparsed = parse_lcov_str(&serialized, &ParseOptions::default());
    assert!(reparsed.diagnostics.is_empty());
    assert_eq!(reparsed.report, report);
    insta::assert_snapshot!("fn_end_line_roundtrip", pretty_json(&reparsed));
    assert_eq!(
        reparsed.report.files["src/fn_end_line.ts"].functions["genericFn(a, b)"].end_line,
        Some(25)
    );
    assert_eq!(
        reparsed.report.files["src/fn_end_line.ts"].functions["plain(x, y)"].end_line,
        None
    );

    let conflict_a = parse_fixture_report("merge_fn_line_conflict/shard_a.lcov");
    let conflict_b = parse_fixture_report("merge_fn_line_conflict/shard_b.lcov");
    let conflict_merged = merge_reports([&conflict_a, &conflict_b]);
    let conflict_reparsed = parse_lcov_str(&to_lcov(&conflict_merged), &ParseOptions::default());
    assert!(conflict_reparsed.diagnostics.is_empty());
    assert_eq!(conflict_reparsed.report, conflict_merged);

    // Keep each end line paired with its own start line.
    let first = parse_lcov_str(
        "SF:src/range.ts\nFN:20,foo\nFNDA:1,foo\nend_of_record\n",
        &ParseOptions::default(),
    )
    .report;
    let second = parse_lcov_str(
        "SF:src/range.ts\nFN:1,5,foo\nFNDA:2,foo\nend_of_record\n",
        &ParseOptions::default(),
    )
    .report;
    let merged_mismatch = merge_reports([&first, &second]);
    assert_eq!(
        merged_mismatch.files["src/range.ts"].functions["foo"].line,
        Some(1)
    );
    assert_eq!(
        merged_mismatch.files["src/range.ts"].functions["foo"].end_line,
        Some(5)
    );
    assert_eq!(
        merged_mismatch.files["src/range.ts"].functions["foo"].hits,
        3
    );

    let same_start = parse_lcov_str(
        "SF:src/range.ts\nFN:20,25,foo\nFNDA:1,foo\nend_of_record\n",
        &ParseOptions::default(),
    )
    .report;
    let merged_match = merge_reports([&first, &same_start]);
    assert_eq!(
        merged_match.files["src/range.ts"].functions["foo"].line,
        Some(20)
    );
    assert_eq!(
        merged_match.files["src/range.ts"].functions["foo"].end_line,
        Some(25)
    );

    let same_record_mismatch = parse_lcov_str(
        "SF:src/range.ts\nFN:20,foo\nFN:1,5,foo\nFNDA:1,foo\nend_of_record\n",
        &ParseOptions::default(),
    )
    .report;
    assert_eq!(
        same_record_mismatch.files["src/range.ts"].functions["foo"].line,
        Some(1)
    );
    assert_eq!(
        same_record_mismatch.files["src/range.ts"].functions["foo"].alternate_definitions[&20],
        None
    );
}

#[test]
fn indexed_aliases_merge_as_one_function_per_source_location() {
    let a = parse_fixture_report("function-groups-a.lcov");
    let b = parse_fixture_report("function-groups-b.lcov");
    let merged = merge_reports([&a, &b]);
    let file = &merged.files["src/templates.cpp"];

    assert_eq!(file.functions_found(), 2);
    assert_eq!(file.functions_hit(), 1);
    let group = &file.function_groups[&10];
    assert_eq!(group.end_line, Some(15));
    assert_eq!(group.aliases["first<int, int>"], u64::MAX);
    assert_eq!(group.aliases["first<float, float>"], 0);
    assert_eq!(group.aliases["first<double, double>"], 3);
    assert_eq!(file.function_groups[&20].aliases["second<long>"], 0);

    let lcov = to_lcov(&merged);
    assert!(lcov.contains("FNF:2\nFNH:1\n"));
    let reparsed = parse_lcov_str(&lcov, &ParseOptions::default());
    assert!(reparsed.diagnostics.is_empty());
    assert_eq!(reparsed.report, merged);
    assert_eq!(to_lcov(&merge_reports([&b, &a])), lcov);
    insta::assert_snapshot!("merge_lcov2_function_groups", lcov);
}

#[test]
fn mixed_function_formats_merge_at_the_indexed_start_line() {
    let legacy = parse_fixture_report("function-groups-legacy.lcov");
    let indexed = parse_fixture_report("function-groups-indexed.lcov");
    let merged = merge_reports([&legacy, &indexed]);
    assert_eq!(merge_reports([&indexed, &legacy]), merged);

    let file = &merged.files["src/mixed.cpp"];
    assert_eq!(file.functions_found(), 4);
    assert_eq!(file.functions_hit(), 1);
    let lcov = to_lcov(&merged);
    assert!(lcov.contains("FN:10,18,render<int>\n"));
    assert!(lcov.contains("FNL:0,10,15\n"));
    assert!(lcov.contains("FNDA:2,render<int>\n"));
    assert!(lcov.contains("FNA:0,3,render<int>\n"));
    assert!(lcov.contains("FNF:4\nFNH:1\n"));
    insta::assert_snapshot!("merge_legacy_and_indexed_functions", lcov);
}

#[test]
fn indexed_groups_without_aliases_round_trip() {
    let report = parse_fixture_report("function-groups-indexed.lcov");
    let file = &report.files["src/mixed.cpp"];
    assert!(file.function_groups[&20].aliases.is_empty());
    assert_eq!(file.function_groups[&20].end_line, Some(23));
    assert!(file.function_groups[&25].aliases.is_empty());
    assert_eq!(file.function_groups[&25].end_line, None);
    let lcov = to_lcov(&report);
    assert!(lcov.contains("FNF:3\nFNH:1\n"));
    let reparsed = parse_lcov_str(&lcov, &ParseOptions::default());
    assert!(reparsed.diagnostics.is_empty());
    assert_eq!(reparsed.report, report);
    insta::assert_snapshot!("serialize_indexed_groups_without_aliases", lcov);
}

#[test]
fn hit_only_shard_remains_unlocated_before_or_after_an_indexed_alias() {
    let legacy = parse_fixture_report("function-groups-legacy.lcov");
    let indexed = parse_fixture_report("function-groups-indexed.lcov");
    let defined = merge_reports([&legacy, &indexed]);
    let hits = parse_fixture_report("function-groups-hit-only.lcov");

    let merged = merge_reports([&defined, &hits]);
    assert_eq!(merged, merge_reports([&hits, &defined]));
    let file = &merged.files["src/mixed.cpp"];
    assert_eq!(file.functions_found(), 4);
    assert!(to_lcov(&merged).contains("FNDA:7,render<int>\n"));
    assert_eq!(file.functions["render<int>"].hits, 7);
    assert_eq!(file.function_groups[&10].aliases["render<int>"], 3);
}

#[test]
fn hit_only_alias_output_is_independent_of_order_and_staging() {
    let shards = [
        parse_fixture_report("function-groups-indexed.lcov"),
        parse_fixture_report("function-groups-hit-only.lcov"),
        parse_fixture_report("function-groups-indexed-conflict.lcov"),
    ];
    let expected = merge_reports([&shards[0], &shards[2], &shards[1]]);
    let expected_lcov = to_lcov(&expected);
    for outcome in order_and_staging_outcomes(&shards) {
        assert_eq!(
            outcome.merged_lcov, expected_lcov,
            "order: {:?}",
            outcome.order
        );
        assert_eq!(outcome.merged, expected, "order: {:?}", outcome.order);
        for (cuts, lcov, diagnostics) in outcome.staged {
            assert!(
                diagnostics.is_empty(),
                "order: {:?}, cuts: {cuts:b}",
                outcome.order
            );
            assert_eq!(
                lcov, expected_lcov,
                "order: {:?}, cuts: {cuts:b}",
                outcome.order
            );
        }
    }
}

#[test]
fn conflicting_legacy_locations_keep_hits_out_of_indexed_groups() {
    let shards = [
        parse_fixture_report("function-groups-location-indexed.lcov"),
        parse_fixture_report("function-groups-location-a.lcov"),
        parse_fixture_report("function-groups-location-b.lcov"),
    ];
    let merged = merge_reports(shards.iter());
    let file = &merged.files["src/location.cpp"];
    assert_eq!((file.functions_found(), file.functions_hit()), (2, 1));
    assert_eq!(file.functions["foo"].alternate_definitions[&20], None);
    let lcov = to_lcov(&merged);
    assert!(lcov.contains("FNL:0,10,15\nFNA:0,0,indexed\n"));
    assert!(lcov.contains("FNF:2\nFNH:1\n"));

    let expected = merge_reports([&shards[0], &shards[2], &shards[1]]);
    let expected_lcov = to_lcov(&expected);
    for outcome in order_and_staging_outcomes(&shards) {
        assert_eq!(
            outcome.merged_lcov, expected_lcov,
            "order: {:?}",
            outcome.order
        );
        assert_eq!(outcome.merged, expected, "order: {:?}", outcome.order);
        for (cuts, lcov, diagnostics) in outcome.staged {
            assert!(
                diagnostics.is_empty(),
                "order: {:?}, cuts: {cuts:b}",
                outcome.order
            );
            assert_eq!(
                lcov, expected_lcov,
                "order: {:?}, cuts: {cuts:b}",
                outcome.order
            );
        }
    }
}

struct OrderAndStagingOutcome {
    order: [usize; 3],
    merged: CoverageReport,
    merged_lcov: String,
    staged: Vec<(u8, String, Vec<ParseDiagnostic>)>,
}

fn order_and_staging_outcomes(shards: &[CoverageReport; 3]) -> Vec<OrderAndStagingOutcome> {
    [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ]
    .into_iter()
    .map(|order| {
        let merged = merge_reports(order.map(|index| &shards[index]));
        let merged_lcov = to_lcov(&merged);
        let staged = (1u8..4)
            .map(|cuts| {
                let mut stage = CoverageReport::default();
                let mut diagnostics = Vec::new();
                for (index, shard) in order.into_iter().enumerate() {
                    merge_into(&mut stage, &shards[shard]);
                    if cuts & (1 << index) != 0 {
                        let reparsed = parse_lcov_str(&to_lcov(&stage), &ParseOptions::default());
                        diagnostics.extend(reparsed.diagnostics);
                        stage = reparsed.report;
                    }
                }
                (cuts, to_lcov(&stage), diagnostics)
            })
            .collect();
        OrderAndStagingOutcome {
            order,
            merged,
            merged_lcov,
            staged,
        }
    })
    .collect()
}
