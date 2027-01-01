use super::*;
use crate::codebase::ts_symbols::FileSymbols;
use std::sync::Arc;

#[test]
fn exhausted_value_flow_is_reported_as_a_query_failure() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/foreign-receiver-work-budget/fixture");
    let files = [root.join("src/shared-4096.mts")];
    let facts = crate::codebase::ts_source::facts::collect_ts_facts(
        &files,
        crate::codebase::ts_source::facts::TsFactPlan {
            imports: true,
            value_flow: true,
            symbols: true,
            ..Default::default()
        },
    );
    let flow = &facts[&files[0]].value_flow;
    assert!(flow.incomplete_reason.is_some());
    assert!(
        flow.bindings.is_empty(),
        "partial value flow must be discarded"
    );
    let diagnostics = QueryDiagnostics::from_prepared(&files, &facts, &root);
    let report = serde_json::to_value(diagnostics).unwrap();
    assert_eq!(report["partial"], true);
    assert_eq!(report["incompleteFiles"][0]["file"], "src/shared-4096.mts");
    assert_eq!(report["incompleteFiles"][0]["reason"], "operational-error");
    assert!(report["incompleteFiles"][0]["message"]
        .as_str()
        .unwrap()
        .contains("per-file work budget"));
}

#[test]
fn prepared_failure_reasons_are_distinct_and_deterministic() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/queries-incomplete/fixture");
    let files: Vec<_> = [
        "unrelated.ts",
        "broken.ts",
        "consumer.ts",
        "target.ts",
        "target.ts",
    ]
    .iter()
    .map(|file| root.join(file))
    .collect();
    let mut facts = TsFactMap::default();
    facts.insert(
        root.join("consumer.ts"),
        TsFileFacts {
            operational_error: Some("source read failed".into()),
            parse_error: Some("legacy error mirror".into()),
            ..Default::default()
        },
    );
    facts.insert(
        root.join("broken.ts"),
        TsFileFacts {
            parse_error: Some("recovered syntax diagnostic".into()),
            symbols: Some(Arc::new(FileSymbols::default())),
            ..Default::default()
        },
    );
    facts.insert(root.join("target.ts"), TsFileFacts::default());
    let diagnostics = QueryDiagnostics::from_prepared(&files, &facts, &root);
    let json = serde_json::to_value(&diagnostics).unwrap();
    assert_eq!(json["partial"], true);
    assert_eq!(json["incompleteFiles"].as_array().unwrap().len(), 4);
    assert_eq!(json["incompleteFiles"][0]["reason"], "parse-error");
    assert_eq!(json["incompleteFiles"][1]["reason"], "operational-error");
    assert_eq!(json["incompleteFiles"][2]["reason"], "missing-symbols");
    assert_eq!(json["incompleteFiles"][3]["reason"], "missing-facts");
    let mut text = Vec::new();
    diagnostics.write_human(&mut text).unwrap();
    let text = String::from_utf8(text).unwrap();
    assert!(text.contains("Partial analysis"));
    assert!(text.contains("consumer.ts [operational-error]: source read failed"));

    facts.get_mut(&root.join("broken.ts")).unwrap().parse_error = None;
    facts
        .get_mut(&root.join("broken.ts"))
        .unwrap()
        .fatal_parse_error = true;
    let fatal = QueryDiagnostics::from_prepared(&[root.join("broken.ts")], &facts, &root);
    assert_eq!(
        serde_json::to_value(fatal).unwrap()["incompleteFiles"][0]["message"],
        "Fatal parser failure"
    );

    facts
        .get_mut(&root.join("broken.ts"))
        .unwrap()
        .fatal_parse_error = false;
    let success = QueryDiagnostics::from_prepared(&[root.join("broken.ts")], &facts, &root);
    assert!(!success.is_partial());
    assert_eq!(
        serde_json::to_value(&success).unwrap()["incompleteFiles"],
        serde_json::json!([])
    );
    let mut text = Vec::new();
    success.write_human(&mut text).unwrap();
    assert!(text.is_empty());
}

#[test]
fn an_unread_include_and_an_unresolved_glob_are_both_kept() {
    let root = Path::new("/repo");
    let glob = || {
        let entry = ("src/modules.ts".into(), Reason::UnresolvedGlob, "g".into());
        QueryDiagnostics::from_entries(vec![entry])
    };
    let reasons = |diagnostics: &QueryDiagnostics| {
        let report = serde_json::to_value(diagnostics).unwrap();
        assert_eq!(report["partial"], true, "{report}");
        let files = report["incompleteFiles"].as_array().unwrap().iter();
        files
            .map(|file| file["reason"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(reasons(&glob()), ["unresolved-glob"]);
    let mut include = QueryDiagnostics::default();
    include.record_unread_include(&root.join("host/lib.rs"), root, "i".into());
    assert_eq!(reasons(&include), ["unread-include"]);
    let mut both = glob();
    both.record_unread_include(&root.join("host/lib.rs"), root, "i".into());
    assert_eq!(reasons(&both), ["unread-include", "unresolved-glob"]);
}

#[test]
fn python_receiver_gaps_carry_their_line_into_json_and_human_output() {
    let root = Path::new("/repo");
    let mut diagnostics = QueryDiagnostics::default();
    let file = root.join("shop.py");
    diagnostics.record_python_receivers([(file.as_path(), 19, "total")], root);
    let report = serde_json::to_value(&diagnostics).unwrap();
    assert_eq!(report["incompleteFiles"][0]["line"], 19);
    let mut text = Vec::new();
    diagnostics.write_human(&mut text).unwrap();
    let text = String::from_utf8(text).unwrap();
    assert!(text.contains("shop.py:19 [unproven-python-receiver]"));
}

#[test]
fn diagnostic_writes_surface_io_errors() {
    struct Fail;
    impl Write for Fail {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("fixture failure"))
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let diagnostics = QueryDiagnostics::from_prepared(
        &[PathBuf::from("candidate.ts")],
        &TsFactMap::default(),
        Path::new("."),
    );
    assert!(diagnostics.write_human(&mut Fail).is_err());
}

#[test]
fn incomplete_cjs_exports_reason_and_dedup() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/ts-cjs-incomplete-exports/fixture");
    let target = root.join("assign.cjs");
    let mut facts = TsFactMap::default();
    facts.insert(
        target.clone(),
        TsFileFacts {
            symbols: Some(Arc::new(FileSymbols {
                incomplete_cjs_exports: true,
                ..FileSymbols::default()
            })),
            ..TsFileFacts::default()
        },
    );
    let mut diagnostics =
        QueryDiagnostics::from_prepared(std::slice::from_ref(&target), &facts, &root);
    diagnostics.record_incomplete_cjs_exports(&target, &root);
    let report = serde_json::to_value(&diagnostics).unwrap();
    assert_eq!(report["partial"], true);
    let items = report["incompleteFiles"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["file"], "assign.cjs");
    assert_eq!(items[0]["reason"], "incomplete-cjs-exports");

    let mut fresh = QueryDiagnostics::default();
    fresh.record_incomplete_cjs_exports(&target, &root);
    let fresh_report = serde_json::to_value(&fresh).unwrap();
    assert_eq!(fresh_report["partial"], true);
    assert_eq!(fresh_report["incompleteFiles"].as_array().unwrap().len(), 1);
    assert_eq!(fresh_report["incompleteFiles"][0]["file"], "assign.cjs");
    assert_eq!(
        fresh_report["incompleteFiles"][0]["reason"],
        "incomplete-cjs-exports"
    );
}
