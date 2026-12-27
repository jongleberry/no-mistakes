use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_rules::redundant_index::{catalog, Options};

fn load_catalog(json: &str) -> SchemaCatalog {
    SchemaCatalog::from_json(json).expect("load the saved schema catalog")
}

#[test]
fn complete_catalog_reports_stale_quoted_allow_list_entries() {
    let schema = load_catalog(include_str!(
        "../../../test-cases/rules/postgres-redundant-index/fixture/quoted-allow-list-identity/schema.json"
    ));
    let diagnostics = catalog::scan(&schema, false).expect("scan the complete catalog");
    let options = Options::new("", [r#"users."idx.note""#.into()], false);
    let findings = catalog::findings("schema.json", &diagnostics, &options);
    assert_eq!(findings.len(), 1);
    assert!(findings[0]
        .message
        .starts_with("stale postgres-redundant-index"));
    assert_eq!(findings[0].target.as_deref(), Some(r#"users."idx.note""#));
}

#[test]
fn catalog_scan_requires_complete_coverage() {
    let schema = load_catalog(include_str!(
        "../../../test-cases/rules/postgres-redundant-index/fixture/catalog-ordering-only/schema.json"
    ));
    let error = catalog::scan(&schema, false)
        .err()
        .expect("reject ordering-only catalog");
    assert!(error.to_string().contains("requires a complete catalog"));
}

#[test]
fn complete_catalog_findings_report_stale_allowed_indexes() {
    let options = Options::new("", ["events.idx_stale".into()], false);
    let findings = catalog::findings("schema.json", &[], &options);
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert!(
        findings[0]
            .message
            .contains("stale postgres-redundant-index allowedIndexes entry: events.idx_stale"),
        "{findings:#?}"
    );
}

#[test]
fn identical_catalog_indexes_keep_the_first_name_and_the_primary_key() {
    let schema = load_catalog(include_str!(
        "../../../test-cases/rules/postgres-redundant-index/fixture/identical/schema.json"
    ));
    let diagnostics = catalog::scan(&schema, false).expect("scan the complete catalog");
    let findings = catalog::findings("schema.json", &diagnostics, &Options::default());
    assert_eq!(findings.len(), 2, "{findings:#?}");
    for (target, cover) in [
        ("orders.orders_tenant_2", "orders_tenant_1"),
        ("orders.orders_id_plain", "orders_pkey"),
    ] {
        assert!(
            findings
                .iter()
                .any(|f| f.target.as_deref() == Some(target) && f.message.contains(cover)),
            "{findings:#?}"
        );
    }
}

#[test]
fn identical_catalog_keys_require_matching_classes_collations_and_payloads() {
    let schema = load_catalog(include_str!(
        "../../../test-cases/rules/postgres-redundant-index/fixture/identical-controls/schema.json"
    ));
    let diagnostics = catalog::scan(&schema, false).expect("scan the complete catalog");
    let findings = catalog::findings("schema.json", &diagnostics, &Options::default());
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].target.as_deref(), Some("events.events_plain"));
    assert!(findings[0].message.contains("events_also_unique"));
}

#[test]
fn identical_catalog_single_key_can_scan_unique_index_backwards() {
    let schema = load_catalog(include_str!(
        "../../../test-cases/rules/postgres-redundant-index/fixture/identical-replay/schema.json"
    ));
    let diagnostics = catalog::scan(&schema, false).expect("scan the complete catalog");
    let findings = catalog::findings("schema.json", &diagnostics, &Options::default());
    assert_eq!(findings.len(), 2, "{findings:#?}");
    for (target, cover) in [
        ("orders.orders_plain", "orders_unique"),
        (r#"quoted."userId_idx""#, "a_idx"),
    ] {
        assert!(
            findings
                .iter()
                .any(|f| f.target.as_deref() == Some(target) && f.message.contains(cover)),
            "{findings:#?}"
        );
    }
}
