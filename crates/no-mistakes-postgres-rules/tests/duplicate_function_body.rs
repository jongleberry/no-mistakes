use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_rules::duplicate_function_body::{compile, evaluate, Options, RULE_ID};

fn load_catalog(json: &str) -> SchemaCatalog {
    SchemaCatalog::from_json(json).expect("load saved schema catalog")
}

#[test]
fn evaluates_saved_fail_and_pass_catalogs() {
    let fail_catalog = load_catalog(include_str!(
        "../../../test-cases/rules/postgres-duplicate-function-body/fixture/fail/schema.json"
    ));
    let opts: Options = serde_yaml::from_str("schemaCatalogPath: schema.json\n").unwrap();
    let compiled = compile(&opts, None).unwrap();
    let findings = evaluate(&fail_catalog, &compiled);
    assert_eq!(findings.len(), 3, "{findings:#?}");
    assert!(findings.iter().all(|finding| finding.rule == RULE_ID));

    let pass_catalog = load_catalog(include_str!(
        "../../../test-cases/rules/postgres-duplicate-function-body/fixture/pass/schema.json"
    ));
    assert!(evaluate(&pass_catalog, &compiled).is_empty());
}
