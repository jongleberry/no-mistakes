use super::super::{supplement_from_value, CatalogTreatment};
use crate::SchemaState;
use no_mistakes_postgres_sql::extract_migration_facts;
use serde_json::json;

pub(super) fn replay(sql: &str) -> SchemaState {
    let facts = extract_migration_facts(sql);
    SchemaState::from_named_files(&[("schema.sql", &facts)])
}

#[test]
fn unaffected_named_index_stays_proven_when_inventory_is_uncertain() {
    let state = replay(
        "
        CREATE TABLE events (id bigint NOT NULL, cents integer NOT NULL);
        CREATE INDEX events_id_idx ON events (id);
        CREATE INDEX ON events ((cents + 1));
        ",
    );
    let clean = supplement_from_value(
        &state,
        None,
        json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "events": {
                    "columns": {
                        "id": { "dataType": "bigint", "nullable": false, "ordinalPosition": 1 },
                        "cents": { "dataType": "integer", "nullable": false, "ordinalPosition": 2 }
                    },
                    "indexes": {
                        "events_id_idx": {
                            "accessMethod": "btree",
                            "definition": "CREATE INDEX events_id_idx ON public.events USING btree (id)",
                            "keys": [{ "column": "id", "opclass": "pg_catalog.int8_ops", "expression": "id", "orderingSupported": true }],
                            "valid": true, "ready": true, "live": true
                        },
                        "events_expr_idx": {
                            "accessMethod": "btree",
                            "definition": "CREATE INDEX events_expr_idx ON public.events USING btree (((cents + 1)))",
                            "keys": [{ "column": null, "opclass": "pg_catalog.int4_ops", "expression": "(cents + 1)", "orderingSupported": true }],
                            "valid": true, "ready": true, "live": true
                        }
                    }
                }
            }
        }),
    )
    .unwrap();
    assert!(clean.conflicts.is_empty(), "{:?}", clean.conflicts);
    let catalog = clean.project(CatalogTreatment::Sql).unwrap();
    let names: Vec<_> = catalog
        .table("events")
        .unwrap()
        .indexes
        .iter()
        .map(|idx| idx.name.as_str())
        .collect();
    assert!(names.contains(&"events_id_idx"));
    assert!(names.contains(&"events_expr_idx"));

    let drifted = supplement_from_value(
        &state,
        None,
        json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "events": {
                    "columns": {
                        "id": { "dataType": "bigint", "nullable": false, "ordinalPosition": 1 },
                        "cents": { "dataType": "integer", "nullable": false, "ordinalPosition": 2 }
                    },
                    "indexes": {
                        "events_id_idx": {
                            "accessMethod": "btree",
                            "definition": "CREATE INDEX events_id_idx ON public.events USING btree (id DESC)",
                            "keys": [{ "column": "id", "expression": "id", "descending": true, "orderingSupported": true }],
                            "valid": true, "ready": true, "live": true
                        }
                    }
                }
            }
        }),
    )
    .unwrap();
    assert!(drifted
        .conflicts
        .iter()
        .any(|c| c.object == "index:public.events.events_id_idx" && c.field == "structure"));

    let mut poisoned_state = state;
    poisoned_state
        .relations
        .get_mut(&("public".into(), "events".into()))
        .unwrap()
        .indexes
        .get_mut("events_id_idx")
        .unwrap()
        .proven = false;
    let adopted = supplement_from_value(
        &poisoned_state,
        None,
        json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "events": {
                    "columns": {
                        "id": { "dataType": "bigint", "nullable": false, "ordinalPosition": 1 },
                        "cents": { "dataType": "integer", "nullable": false, "ordinalPosition": 2 }
                    },
                    "indexes": {
                        "events_id_idx": {
                            "accessMethod": "btree",
                            "definition": "CREATE INDEX events_id_idx ON public.events USING btree (id DESC)",
                            "keys": [{ "column": "id", "expression": "id", "descending": true, "orderingSupported": true }],
                            "valid": true, "ready": true, "live": true
                        }
                    }
                }
            }
        }),
    )
    .unwrap();
    assert!(adopted.conflicts.is_empty(), "{:?}", adopted.conflicts);
    assert!(adopted
        .project(CatalogTreatment::Sql)
        .unwrap()
        .table("events")
        .unwrap()
        .indexes[0]
        .definition
        .contains("id DESC"));
}

#[test]
fn attached_partition_conflict_preserves_sql_state() {
    let state = replay(
        "
        CREATE TABLE metrics (id bigint NOT NULL) PARTITION BY RANGE (id);
        CREATE INDEX metrics_id_idx ON metrics (id);
        CREATE TABLE metrics_p1 PARTITION OF metrics FOR VALUES FROM (1) TO (100);
        ",
    );
    let relation = state.relation("public", "metrics_p1").unwrap();
    let mut baseline =
        crate::catalog::supplement::coverage::static_snapshot(&state, Some("public"))
            .tables
            .remove("metrics_p1")
            .unwrap();
    let mut candidate = baseline.clone();
    candidate
        .indexes
        .get_mut("metrics_p1_id_idx")
        .unwrap()
        .attached_partition = Some(false);
    let mut conflicts = Vec::new();
    let mut context = crate::catalog::supplement::table::Comparison::new(
        "public.metrics_p1".into(),
        &mut conflicts,
    );
    super::merge(
        relation,
        &mut baseline.indexes,
        &candidate.indexes,
        None,
        |_| None,
        &mut context,
    );
    assert!(conflicts.iter().any(|c| c.field == "attachedPartition"
        && c.object == "index:public.metrics_p1.metrics_p1_id_idx"));
    assert_eq!(
        baseline.indexes["metrics_p1_id_idx"].attached_partition,
        Some(true)
    );

    let mut omitted = baseline.clone();
    omitted
        .indexes
        .get_mut("metrics_p1_id_idx")
        .unwrap()
        .attached_partition = None;
    let mut ok_conflicts = Vec::new();
    let mut ok_ctx = crate::catalog::supplement::table::Comparison::new(
        "public.metrics_p1".into(),
        &mut ok_conflicts,
    );
    super::merge(
        relation,
        &mut baseline.indexes,
        &omitted.indexes,
        None,
        |_| None,
        &mut ok_ctx,
    );
    assert!(ok_conflicts.is_empty(), "{:?}", ok_conflicts);
    assert_eq!(
        baseline.indexes["metrics_p1_id_idx"].attached_partition,
        Some(true)
    );
}

#[test]
fn explicit_opclass_and_collation_checked_independently_of_ordering_supported() {
    let state = replay(
        "
        CREATE TABLE docs (id bigint NOT NULL, code text NOT NULL);
        CREATE INDEX docs_op_idx ON docs (code text_pattern_ops);
        CREATE INDEX docs_col_idx ON docs (code COLLATE \"C\");
        CREATE INDEX docs_plain_idx ON docs (id);
        ",
    );
    let docs_cols = json!({
        "id": { "dataType": "bigint", "nullable": false, "ordinalPosition": 1 },
        "code": { "dataType": "text", "nullable": false, "ordinalPosition": 2 }
    });
    let ok = supplement_from_value(
        &state,
        None,
        json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "docs": {
                    "columns": docs_cols,
                    "indexes": {
                        "docs_op_idx": {
                            "accessMethod": "btree",
                            "definition": "CREATE INDEX docs_op_idx ON public.docs USING btree (code text_pattern_ops)",
                            "keys": [{ "column": "code", "opclass": "pg_catalog.text_pattern_ops", "expression": "code", "orderingSupported": false }],
                            "valid": true, "ready": true, "live": true
                        },
                        "docs_col_idx": {
                            "accessMethod": "btree",
                            "definition": "CREATE INDEX docs_col_idx ON public.docs USING btree (code COLLATE \"C\")",
                            "keys": [{ "column": "code", "opclass": "pg_catalog.text_ops", "collation": "pg_catalog.\"C\"", "expression": "code", "orderingSupported": false }],
                            "valid": true, "ready": true, "live": true
                        },
                        "docs_plain_idx": {
                            "accessMethod": "btree",
                            "definition": "CREATE INDEX docs_plain_idx ON public.docs USING btree (id)",
                            "keys": [{ "column": "id", "opclass": "pg_catalog.int8_ops", "expression": "id", "orderingSupported": true }],
                            "valid": true, "ready": true, "live": true
                        }
                    }
                }
            }
        }),
    )
    .unwrap();
    assert!(ok.conflicts.is_empty(), "{:?}", ok.conflicts);

    let bad = supplement_from_value(
        &state,
        None,
        json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "docs": {
                    "columns": docs_cols,
                    "indexes": {
                        "docs_op_idx": {
                            "accessMethod": "btree",
                            "definition": "CREATE INDEX docs_op_idx ON public.docs USING btree (code varchar_pattern_ops)",
                            "keys": [{ "column": "code", "opclass": "pg_catalog.varchar_pattern_ops", "expression": "code", "orderingSupported": false }],
                            "valid": true, "ready": true, "live": true
                        },
                        "docs_col_idx": {
                            "accessMethod": "btree",
                            "definition": "CREATE INDEX docs_col_idx ON public.docs USING btree (code COLLATE \"POSIX\")",
                            "keys": [{ "column": "code", "collation": "pg_catalog.\"POSIX\"", "expression": "code", "orderingSupported": false }],
                            "valid": true, "ready": true, "live": true
                        },
                        "docs_plain_idx": {
                            "accessMethod": "btree",
                            "definition": "CREATE INDEX docs_plain_idx ON public.docs USING btree (id)",
                            "keys": [{ "column": "id", "expression": "id", "orderingSupported": false }],
                            "valid": true, "ready": true, "live": true
                        }
                    }
                }
            }
        }),
    )
    .unwrap();
    for expected in [
        "index:public.docs.docs_op_idx",
        "index:public.docs.docs_col_idx",
        "index:public.docs.docs_plain_idx",
    ] {
        assert!(
            bad.conflicts.iter().any(|c| c.object == expected),
            "{:?}",
            bad.conflicts
        );
    }

    let qualified_state = replay(
        "
        CREATE TABLE docs (id bigint NOT NULL, code text NOT NULL);
        CREATE INDEX docs_op_idx ON docs (code pg_catalog.text_pattern_ops);
        CREATE INDEX docs_col_idx ON docs (code COLLATE pg_catalog.\"C\");
        ",
    );
    let schema_mismatch = supplement_from_value(
        &qualified_state,
        None,
        json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "docs": {
                    "columns": docs_cols,
                    "indexes": {
                        "docs_op_idx": {
                            "accessMethod": "btree",
                            "definition": "CREATE INDEX docs_op_idx ON public.docs USING btree (code custom.text_pattern_ops)",
                            "keys": [{ "column": "code", "opclass": "custom.text_pattern_ops", "expression": "code", "orderingSupported": false }],
                            "valid": true, "ready": true, "live": true
                        },
                        "docs_col_idx": {
                            "accessMethod": "btree",
                            "definition": "CREATE INDEX docs_col_idx ON public.docs USING btree (code COLLATE \"C\")",
                            "keys": [{ "column": "code", "expression": "code", "orderingSupported": false }],
                            "valid": true, "ready": true, "live": true
                        }
                    }
                }
            }
        }),
    )
    .unwrap();
    for expected in [
        "index:public.docs.docs_op_idx",
        "index:public.docs.docs_col_idx",
    ] {
        assert!(
            schema_mismatch
                .conflicts
                .iter()
                .any(|c| c.object == expected),
            "{:?}",
            schema_mismatch.conflicts
        );
    }
}

#[test]
fn dropped_dependent_and_if_not_exists_under_uncertain_inventory_stay_unproven() {
    let state = replay(
        "
        CREATE SEQUENCE seq;
        CREATE TABLE items (id bigint NOT NULL);
        CREATE INDEX items_expr_idx ON items ((id + 1));
        DROP SEQUENCE seq CASCADE;
        CREATE TABLE events (id bigint NOT NULL, cents integer NOT NULL);
        CREATE INDEX ON events ((cents + 1));
        CREATE INDEX IF NOT EXISTS events_other_idx ON events (id);
        ",
    );
    assert!(!state.relation("public", "items").unwrap().indexes["items_expr_idx"].proven);
    assert!(!state.relation("public", "events").unwrap().indexes["events_other_idx"].proven);

    let ok = supplement_from_value(
        &state,
        None,
        json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "items": {
                    "columns": { "id": { "dataType": "bigint", "nullable": false, "ordinalPosition": 1 } },
                    "indexes": {}
                },
                "events": {
                    "columns": {
                        "id": { "dataType": "bigint", "nullable": false, "ordinalPosition": 1 },
                        "cents": { "dataType": "integer", "nullable": false, "ordinalPosition": 2 }
                    },
                    "indexes": {
                        "events_other_idx": {
                            "accessMethod": "btree",
                            "definition": "CREATE INDEX events_other_idx ON public.events USING btree (id DESC)",
                            "keys": [{ "column": "id", "expression": "id", "descending": true, "orderingSupported": true }],
                            "valid": true, "ready": true, "live": true
                        }
                    }
                }
            }
        }),
    )
    .unwrap();
    assert!(ok.conflicts.is_empty(), "{:?}", ok.conflicts);
    let projected = ok.project(CatalogTreatment::Sql).unwrap();
    let events = &projected.table("events").unwrap().indexes;
    assert!(events
        .iter()
        .any(|i| i.name == "events_other_idx" && i.definition.contains("DESC")));
}

#[test]
fn partition_attach_does_not_reuse_index_with_different_collation() {
    let state = replay(
        "
        CREATE TABLE p (code text) PARTITION BY RANGE (code);
        CREATE INDEX p_idx ON p (code);
        CREATE TABLE p1 (code text);
        CREATE INDEX p1_idx ON p1 (code COLLATE \"C\");
        ALTER TABLE p ATTACH PARTITION p1 FOR VALUES FROM ('a') TO ('z');
        ",
    );
    let p1 = state.relation("public", "p1").unwrap();
    assert!(!p1.coverage.indexes.is_proven());
    assert!(p1.indexes["p1_idx"].partition_of.is_none());
}

#[test]
fn incomplete_partition_attachment_keeps_sibling_index_proven() {
    let state = replay(
        "
        CREATE TABLE p (id bigint NOT NULL, tag text NOT NULL) PARTITION BY RANGE (id);
        CREATE TABLE p1 PARTITION OF p FOR VALUES FROM (1) TO (100);
        CREATE INDEX p_complete_idx ON p (id);
        CREATE INDEX p_incomplete_idx ON ONLY p (tag);
        ",
    );
    let parent = state.relation("public", "p").unwrap();
    assert!(!parent.coverage.indexes.is_proven());
    assert!(parent.indexes["p_complete_idx"].proven);
    assert!(parent.indexes["p_incomplete_idx"].proven);

    let drift = supplement_from_value(
        &state,
        None,
        json!({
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
                    "indexes": {
                        "p_complete_idx": {
                            "accessMethod": "btree",
                            "definition": "CREATE INDEX p_complete_idx ON ONLY public.p USING btree (tag)",
                            "keys": [{ "column": "tag", "expression": "tag", "orderingSupported": true }],
                            "valid": true, "ready": true, "live": true
                        },
                        "p_incomplete_idx": {
                            "accessMethod": "btree",
                            "definition": "CREATE INDEX p_incomplete_idx ON public.p USING btree (tag)",
                            "keys": [{ "column": "tag", "expression": "tag", "orderingSupported": true }],
                            "valid": true, "ready": true, "live": true
                        }
                    }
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
    .unwrap();
    assert!(drift
        .conflicts
        .iter()
        .any(|c| c.object == "index:public.p.p_complete_idx"));
    assert!(!drift
        .conflicts
        .iter()
        .any(|c| c.object == "index:public.p.p_incomplete_idx"));
}
