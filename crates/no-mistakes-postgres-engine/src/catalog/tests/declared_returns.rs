use super::load_fixture;
use crate::catalog::{
    CatalogColumn, PartitionKey, PartitionKeyElement, PartitionStrategy, RelationKind,
    SchemaCatalog,
};

#[test]
fn declared_function_cardinality_keeps_uncertain_and_set_overloads() {
    let catalog = load_fixture("declared-returns.json").unwrap();
    let functions = catalog
        .functions()
        .map(|function| (function.name.as_str(), function.returns_set))
        .collect::<std::collections::BTreeMap<_, _>>();
    for name in ["fn_remaining", "fn_body_text"] {
        assert_eq!(functions[name], Some(false), "{name}");
    }
    for name in ["fn_set", "fn_table", "fn_explicit_set", "fn_conflict"] {
        assert_eq!(functions[name], Some(true), "{name}");
    }
    for name in ["fn_malformed", "fn_wrong_name", "fn_wrong_schema"] {
        assert_eq!(functions[name], None, "{name}");
    }
    let names = catalog.scalar_function_names();
    assert!(names.contains(&vec!["ScalarName".into()]));
    assert!(!names.contains(&vec!["scalarname".into()]));
    assert!(names.contains(&vec!["fn_remaining".into()]));
    assert!(names.contains(&vec!["public".into(), "fn_remaining".into()]));
    for name in [
        "fn_set",
        "fn_table",
        "fn_mixed",
        "fn_unknown_overload",
        "fn_malformed",
        "fn_wrong_name",
        "fn_wrong_schema",
        "fn_explicit_set",
        "fn_conflict",
    ] {
        assert!(!names.contains(&vec![name.into()]), "{name}");
    }
}

#[test]
fn uncertain_definitions_and_invalid_qualified_names_are_not_scalar() {
    let catalog = load_fixture("declared-returns.json").unwrap();
    let functions = catalog
        .functions()
        .map(|f| (f.key.as_str(), f))
        .collect::<std::collections::BTreeMap<_, _>>();
    for key in [
        "fn_out_only(OUT value integer)",
        "fn_non_function()",
        "fn_multiple()",
        "db.public.fn_three_key()",
        "fn_three_declared()",
    ] {
        assert_eq!(functions[key].returns_set, None, "{key}");
    }
    let names = catalog.scalar_function_names();
    assert!(!names.contains(&vec![
        "db".into(),
        "public".into(),
        "fn_known_scalar".into()
    ]));
    let set = functions["fn_set(uuid)"];
    assert_eq!(
        super::super::function_cardinality::resolve(
            None,
            &set.definition,
            &set.name,
            "",
            Some("public")
        ),
        Some(true)
    );
}

#[test]
fn scalar_metadata_without_a_catalog_schema_cannot_establish_names() {
    let catalog = load_fixture("no-schema-scalar.json").unwrap();
    assert!(catalog
        .functions()
        .all(|function| function.returns_set == Some(false)));
    assert!(catalog.scalar_function_names().is_empty());
}

#[test]
fn function_set_metadata_preserves_known_and_legacy_values() {
    assert!(load_fixture("full.json")
        .unwrap()
        .scalar_function_names()
        .is_empty());
    let catalog = load_fixture("returns-set.json").unwrap();
    let functions = catalog
        .functions()
        .map(|f| (f.key.as_str(), f.returns_set))
        .collect::<std::collections::BTreeMap<_, _>>();
    assert_eq!(functions["known_scalar()"], Some(false));
    assert_eq!(functions["known_set()"], Some(true));
    assert_eq!(functions["legacy_set()"], Some(true));
    let names = catalog.scalar_function_names();
    assert!(std::sync::Arc::ptr_eq(
        &names,
        &catalog.scalar_function_names()
    ));
    assert!(names.contains(&vec!["known_scalar".into()]));
    assert!(names.contains(&vec!["public".into(), "known_scalar".into()]));
    assert!(names.contains(&vec!["Mixed".into()]));
    assert!(names.contains(&vec!["other".into(), "external".into()]));
    assert!(!names.contains(&vec!["external".into()]));
    for name in ["known_set", "legacy_set", "mixed", "unknown"] {
        assert!(!names.contains(&vec![name.into()]));
        assert!(!names.contains(&vec!["public".into(), name.into()]));
    }
}

pub(super) fn assert_related_objects(catalog: &SchemaCatalog) {
    let events = catalog.table("events").unwrap();
    assert_eq!(events.relation_kind, RelationKind::PartitionedTable);
    assert_eq!(events.primary_key, None);
    assert_eq!(events.columns, Vec::<CatalogColumn>::new());
    assert_eq!(
        events.partition_key,
        Some(PartitionKey {
            default_only: None,
            default_leaf_only: None,
            strategy: PartitionStrategy::Range,
            elements: vec![PartitionKeyElement::Column("account_id".to_string())],
        })
    );

    let functions = catalog.functions().collect::<Vec<_>>();
    assert_eq!(functions[0].key, "fn_touch");
    assert_eq!(functions[0].name, "fn_touch");
    assert_eq!(functions[0].signature, None);
    assert_eq!(functions[0].language.as_deref(), Some("plpgsql"));
    assert!(functions[0].returns_trigger);
    assert_eq!(
        functions[0].body.as_deref(),
        Some("\nBEGIN\n  NEW.updated_at = now();\n  RETURN NEW; -- $$\nEND\n")
    );
    assert!(functions[0].body.as_deref().unwrap().contains("$$"));
    assert_eq!(functions[1].key, "fn_touch(col text)");
    assert_eq!(functions[1].name, "fn_touch");
    assert_eq!(functions[1].signature.as_deref(), Some("col text"));
    assert_eq!(functions[1].language.as_deref(), Some("plpgsql"));
    assert!(functions[1].returns_trigger);
    assert_eq!(
        functions[1].body.as_deref(),
        Some("\nBEGIN\n  RETURN NEW;\nEND\n")
    );

    let enums = catalog.enums().collect::<Vec<_>>();
    assert_eq!(enums[0].name, "account_plans");
    assert_eq!(enums[0].values, ["free".to_string(), "pro".to_string()]);
    let views = catalog.views().collect::<Vec<_>>();
    assert_eq!(views[0].name, "account_counts");
    assert!(views[0].materialized);
    assert_eq!(views[0].definition, "SELECT count(*) AS n FROM accounts");
    assert_eq!(views[0].comment, None);
    let indexes = views[0].indexes.as_ref().unwrap();
    assert_eq!(indexes.len(), 4);
    assert!(indexes[0].unique && indexes[0].valid && indexes[0].ready && indexes[0].live);
    assert_eq!(indexes[0].keys[0].column.as_deref(), Some("n"));
    assert!(!indexes[1].live);
    assert!(!indexes[2].valid);
    assert!(!indexes[3].ready);
    assert_eq!(views[1].name, "active_accounts");
    assert!(!views[1].materialized);
    assert!(views[1].indexes.is_none());
    assert_eq!(views[1].comment.as_deref(), Some("active accounts"));
}
