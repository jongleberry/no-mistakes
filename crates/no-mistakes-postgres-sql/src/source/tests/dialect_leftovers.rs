use super::super::PostgresSqlStatementKind as Kind;
use super::{facts, fixture};

#[test]
fn drop_domain_inside_conditionals_keeps_all_targets_and_spans() {
    let sql = fixture("parser-leftovers-clean.sql");
    let report = facts("parser-leftovers-clean.sql");
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);

    let Kind::DoBlock { block } = &report.statements[0].facts else {
        panic!("expected DoBlock, got {:?}", report.statements[0].facts);
    };
    assert!(block.complete, "{:?}", block.diagnostics);
    let Kind::Conditional { branches } = &block.statements[0].facts else {
        panic!("expected Conditional, got {:?}", block.statements[0].facts);
    };
    assert_eq!(branches.len(), 3);

    let first = &branches[0].statements[0];
    assert_eq!(
        first.sql,
        &sql[first.span.start.offset..first.span.end.offset]
    );
    let Kind::Drop { drop } = &first.facts else {
        panic!("expected DROP DOMAIN in IF, got {:?}", first.facts);
    };
    assert_eq!(drop.object_type, "DOMAIN");
    assert_eq!(
        drop.names
            .iter()
            .map(|n| n.sql.as_str())
            .collect::<Vec<_>>(),
        ["alder_code"]
    );
    assert!(!drop.if_exists && !drop.cascade && !drop.restrict);

    let second = &branches[1].statements[0];
    assert_eq!(
        second.sql,
        &sql[second.span.start.offset..second.span.end.offset]
    );
    let Kind::Drop { drop } = &second.facts else {
        panic!("expected DROP DOMAIN in ELSIF, got {:?}", second.facts);
    };
    assert_eq!(drop.object_type, "DOMAIN");
    assert_eq!(
        drop.names
            .iter()
            .map(|n| n.sql.as_str())
            .collect::<Vec<_>>(),
        ["birch_code", "grove.cedar_code"]
    );
    assert!(drop.if_exists && drop.cascade && !drop.restrict);

    let third = &branches[2].statements[0];
    assert_eq!(
        third.sql,
        &sql[third.span.start.offset..third.span.end.offset]
    );
    let Kind::Drop { drop } = &third.facts else {
        panic!("expected DROP DOMAIN in ELSE, got {:?}", third.facts);
    };
    assert_eq!(drop.object_type, "DOMAIN");
    assert_eq!(
        drop.names
            .iter()
            .map(|n| n.sql.as_str())
            .collect::<Vec<_>>(),
        ["clover_code"]
    );
    assert!(!drop.if_exists && !drop.cascade && drop.restrict);

    let Kind::DoBlock {
        block: nested_block,
    } = &report.statements[1].facts
    else {
        panic!(
            "expected nested DoBlock, got {:?}",
            report.statements[1].facts
        );
    };
    assert!(nested_block.complete, "{:?}", nested_block.diagnostics);
    let Kind::Conditional { branches: outer } = &nested_block.statements[0].facts else {
        panic!("expected outer Conditional");
    };
    let Kind::Conditional { branches: inner } = &outer[0].statements[0].facts else {
        panic!("expected inner Conditional");
    };
    let Kind::Drop { drop } = &inner[0].statements[0].facts else {
        panic!(
            "expected nested DROP DOMAIN, got {:?}",
            inner[0].statements[0].facts
        );
    };
    assert_eq!(
        drop.names
            .iter()
            .map(|n| n.sql.as_str())
            .collect::<Vec<_>>(),
        ["hazel_code", "pine_code"]
    );
}

#[test]
fn materialized_view_options_accept_namespaced_and_bare_keys() {
    let report = facts("parser-leftovers-clean.sql");
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    for (index, statement) in report.statements.iter().enumerate().take(8).skip(2) {
        assert!(
            matches!(statement.facts, Kind::Other),
            "statement {index} ({}): {:?}",
            statement.sql,
            statement.facts
        );
    }
}

#[test]
fn unicode_function_body_parses_after_extended_attributes() {
    let report = facts("parser-leftovers-clean.sql");
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    for (index, statement) in report.statements.iter().enumerate().take(12).skip(8) {
        let Kind::CreateFunction { function } = &statement.facts else {
            panic!(
                "expected CreateFunction at {index} ({}), got {:?}",
                statement.sql, statement.facts
            );
        };
        assert!(function.language.is_some(), "missing language at {index}");
        assert!(function.body_sql.is_some(), "missing body_sql at {index}");
    }
}

#[test]
fn table_like_accepts_new_table_clauses() {
    let report = facts("parser-leftovers-clean.sql");
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    let expected_tables = [
        ("willow_copy", 0),
        ("willow_opts", 0),
        ("willow_no_oids", 0),
        ("willow_temp", 0),
        ("willow_ext", 1),
        ("willow_temporal", 2),
        ("willow_nn", 1),
        ("willow_part", 0),
        ("willow_inherited_nn", 0),
        ("willow_inherits", 0),
        ("willow_with_commit_ts", 0),
    ];
    for (offset, (expected_name, expected_cols)) in expected_tables.iter().enumerate() {
        let index = 12 + offset;
        let Kind::CreateTable { table, columns, .. } = &report.statements[index].facts else {
            panic!(
                "expected CreateTable at {index} ({}), got {:?}",
                report.statements[index].sql, report.statements[index].facts
            );
        };
        assert_eq!(table.sql, *expected_name);
        assert_eq!(columns.len(), *expected_cols, "statement {index}");
    }
}

#[test]
fn typed_tables_accept_partition_with_on_commit_and_tablespace() {
    let report = facts("parser-leftovers-clean.sql");
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    let expected_tables = [
        ("lichen_part", 0),
        ("lichen_part_ops", 0),
        ("lichen_with", 0),
        ("lichen_commit", 0),
        ("lichen_commit_ts", 0),
        ("lichen_drop", 0),
        ("lichen_ts_only", 0),
        ("lichen_cols", 2),
        ("lichen_empty", 0),
    ];
    for (offset, (expected_name, expected_cols)) in expected_tables.iter().enumerate() {
        let index = 23 + offset;
        let Kind::CreateTable { table, columns, .. } = &report.statements[index].facts else {
            panic!(
                "expected CreateTable at {index} ({}), got {:?}",
                report.statements[index].sql, report.statements[index].facts
            );
        };
        assert_eq!(table.sql, *expected_name);
        assert_eq!(columns.len(), *expected_cols, "statement {index}");
        if *expected_name == "lichen_cols" {
            assert!(!columns[0].nullable && !columns[1].nullable);
        }
    }
}

#[test]
fn invalid_leftover_forms_diagnose_and_recover() {
    let report = facts("parser-leftovers-invalid.sql");
    assert_eq!(
        report.statements.len(),
        4,
        "expected SELECT 1, two incomplete DO blocks, SELECT 2; got {:?}",
        report.statements
    );
    assert!(matches!(report.statements[0].facts, Kind::Select { .. }));
    assert_eq!(report.statements[0].sql, "SELECT 1;");
    for index in [1, 2] {
        let Kind::DoBlock { block } = &report.statements[index].facts else {
            panic!("expected DoBlock at {index}");
        };
        assert!(!block.complete, "expected incomplete DO block at {index}");
        assert!(
            !block.diagnostics.is_empty(),
            "expected diagnostics in DO block at {index}"
        );
    }
    assert!(matches!(report.statements[3].facts, Kind::Select { .. }));
    assert_eq!(report.statements[3].sql, "SELECT 2;");
    assert_eq!(
        report.diagnostics.len(),
        14,
        "diagnostics: {:?}",
        report.diagnostics
    );
}
