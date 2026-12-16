use super::super::supplement_from_value;
use super::merge;
use super::tests::replay;

#[test]
fn completed_partition_index_after_detach_keeps_proof_and_reports_drift() {
    let state = replay(
        "
        CREATE TABLE p (id bigint NOT NULL) PARTITION BY RANGE (id);
        CREATE TABLE p1 PARTITION OF p FOR VALUES FROM (1) TO (100);
        CREATE TABLE p2 PARTITION OF p FOR VALUES FROM (100) TO (200);
        CREATE INDEX p_idx ON ONLY p (id);
        ALTER TABLE p DETACH PARTITION p1;
        CREATE INDEX p2_idx ON p2 (id);
        ALTER INDEX p_idx ATTACH PARTITION p2_idx;
    ",
    );
    let p = state.relation("public", "p").unwrap();
    assert!(p.indexes["p_idx"].proven);

    let drifted = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "p": {
                    "relationKind": "partitioned table",
                    "columns": { "id": { "dataType": "bigint", "nullable": false, "ordinalPosition": 1 } },
                    "physicalPartition": { "key": "RANGE (id)", "defaultOnly": false },
                    "indexes": {
                        "p_idx": {
                            "accessMethod": "btree",
                            "definition": "CREATE INDEX p_idx ON public.p USING btree (id DESC)",
                            "keys": [{ "column": "id", "expression": "id", "descending": true, "orderingSupported": true }],
                            "valid": true, "ready": true, "live": true
                        }
                    }
                },
                "p2": {
                    "partitionOf": "p",
                    "columns": { "id": { "dataType": "bigint", "nullable": false, "ordinalPosition": 1 } },
                    "indexes": {
                        "p2_idx": {
                            "accessMethod": "btree",
                            "definition": "CREATE INDEX p2_idx ON public.p2 USING btree (id DESC)",
                            "keys": [{ "column": "id", "expression": "id", "descending": true, "orderingSupported": true }],
                            "partitionOf": "p_idx",
                            "valid": true, "ready": true, "live": true
                        }
                    }
                }
            }
        }),
    )
    .unwrap();
    assert!(
        drifted
            .conflicts
            .iter()
            .any(|c| c.object == "index:public.p.p_idx" && c.field == "structure"),
        "{:?}",
        drifted.conflicts
    );

    let mut baseline = super::super::static_snapshot(&state, Some("public"))
        .tables
        .remove("p")
        .unwrap();
    let candidate = baseline.clone();
    let mut direct_conflicts = Vec::new();
    let mut ctx = super::super::table::Comparison::new("public.p".into(), &mut direct_conflicts);
    merge(
        p,
        &mut baseline.indexes,
        &candidate.indexes,
        None,
        |_| None,
        &mut ctx,
    );
    assert!(
        direct_conflicts
            .iter()
            .any(|c| c.object == "index:public.p.p_idx" && c.field == "structure"),
        "{direct_conflicts:?}"
    );
}

#[test]
fn incomplete_partition_attachment_still_reports_structural_drift() {
    let state = replay(
        "
        CREATE TABLE p (id bigint NOT NULL, tag text NOT NULL) PARTITION BY RANGE (id);
        CREATE TABLE p1 PARTITION OF p FOR VALUES FROM (1) TO (100);
        CREATE INDEX p_complete_idx ON p (id);
        CREATE INDEX p_incomplete_idx ON ONLY p (tag);
        ",
    );
    let catalog = |indexes: serde_json::Value| {
        supplement_from_value(
            &state,
            Some("public"),
            serde_json::json!({
                "formatVersion": 2,
                "coverage": "complete",
                "schema": "public",
                "tables": {
                    "p": {
                        "relationKind": "partitioned table",
                        "columns": {
                            "id": { "dataType": "bigint", "nullable": false, "ordinalPosition": 1 },
                            "tag": { "dataType": "text", "nullable": false, "ordinalPosition": 2 }
                        },
                        "physicalPartition": { "key": "RANGE (id)", "defaultOnly": false },
                        "indexes": indexes
                    },
                    "p1": {
                        "partitionOf": "p",
                        "columns": {
                            "id": { "dataType": "bigint", "nullable": false, "ordinalPosition": 1 },
                            "tag": { "dataType": "text", "nullable": false, "ordinalPosition": 2 }
                        },
                        "indexes": {
                            "p1_id_idx": {
                                "accessMethod": "btree",
                                "definition": "CREATE INDEX p1_id_idx ON public.p1 USING btree (id)",
                                "keys": [{ "column": "id", "expression": "id", "orderingSupported": true }],
                                "partitionOf": "p_complete_idx",
                                "valid": true, "ready": true, "live": true
                            }
                        }
                    }
                }
            }),
        )
        .unwrap()
    };

    let missing = catalog(serde_json::json!({
        "p_complete_idx": {
            "accessMethod": "btree",
            "definition": "CREATE INDEX p_complete_idx ON public.p USING btree (id)",
            "keys": [{ "column": "id", "expression": "id", "orderingSupported": true }],
            "valid": true, "ready": true, "live": true
        }
    }));
    assert!(
        missing
            .conflicts
            .iter()
            .any(|c| c.object == "index:public.p.p_incomplete_idx" && c.field == "structure"),
        "{:?}",
        missing.conflicts
    );

    let wrong_column = catalog(serde_json::json!({
        "p_complete_idx": {
            "accessMethod": "btree",
            "definition": "CREATE INDEX p_complete_idx ON public.p USING btree (id)",
            "keys": [{ "column": "id", "expression": "id", "orderingSupported": true }],
            "valid": true, "ready": true, "live": true
        },
        "p_incomplete_idx": {
            "accessMethod": "btree",
            "definition": "CREATE INDEX p_incomplete_idx ON ONLY public.p USING btree (id)",
            "keys": [{ "column": "id", "expression": "id", "orderingSupported": true }],
            "valid": true, "ready": true, "live": true
        }
    }));
    assert!(
        wrong_column
            .conflicts
            .iter()
            .any(|c| c.object == "index:public.p.p_incomplete_idx" && c.field == "structure"),
        "{:?}",
        wrong_column.conflicts
    );
}
