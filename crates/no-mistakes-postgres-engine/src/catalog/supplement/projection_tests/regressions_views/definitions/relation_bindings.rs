#[test]
fn pg_prefixed_application_table_reconciles_but_a_system_namesake_conflicts() {
    let result = load("view-reconciliation.sql", "view-reconciliation.json");
    assert!(!result.conflicts.iter().any(|conflict| {
        conflict.object == "view:public.pg_job_ids" && conflict.field == "definition"
    }));
    assert!(result
        .resolved
        .get(&("public".into(), "pg_job_ids".into()))
        .unwrap()
        .contains(&Category::Columns));

    let conflict = result
        .conflicts
        .iter()
        .find(|conflict| conflict.object == "view:public.system_shadow_ids")
        .unwrap();
    assert_eq!(conflict.field, "definition");
    let sql = result.project(CatalogTreatment::Sql).unwrap();
    let view = sql.view_relation("system_shadow_ids").unwrap();
    assert_eq!(view.columns.as_ref().unwrap()["id"].data_type, "integer");
}

#[test]
fn nonrecursive_cte_definition_qualification_difference_reconciles_columns() {
    let result = load("view-reconciliation.sql", "view-reconciliation.json");
    assert!(!result.conflicts.iter().any(|conflict| {
        conflict.object == "view:public.cte_body_account_ids" && conflict.field == "definition"
    }));
    assert!(result
        .resolved
        .get(&("public".into(), "cte_body_account_ids".into()))
        .unwrap()
        .contains(&Category::Columns));
}

#[test]
fn recursive_cte_definition_qualification_difference_stays_a_conflict() {
    let result = load("view-reconciliation.sql", "view-reconciliation.json");
    let conflict = result
        .conflicts
        .iter()
        .find(|conflict| conflict.object == "view:public.recursive_shadowed_account_ids")
        .unwrap();
    assert_eq!(conflict.field, "definition");
    assert!(result
        .project(CatalogTreatment::Sql)
        .unwrap()
        .view_relation("recursive_shadowed_account_ids")
        .unwrap()
        .columns
        .is_none());
}

#[test]
fn redundant_output_alias_and_quotes_reconcile_column_evidence() {
    let result = load("view-reconciliation.sql", "view-reconciliation.json");
    assert!(!result.conflicts.iter().any(|conflict| {
        conflict.object == "view:public.redundant_alias_account_ids"
            && conflict.field == "definition"
    }));
    assert!(result
        .resolved
        .get(&("public".into(), "redundant_alias_account_ids".into()))
        .unwrap()
        .contains(&Category::Columns));
}
