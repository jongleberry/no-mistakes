use super::factory_options::compile_transaction_factories;
use super::options::{
    compile_options, normalize_end_methods, Options, TransactionFactoryOption,
    TransactionHelperOption,
};

fn factory(
    module: &str,
    export: &str,
    pool_argument: Option<usize>,
    end_methods: Option<Vec<&str>>,
) -> TransactionFactoryOption {
    TransactionFactoryOption {
        module: module.to_owned(),
        export: export.to_owned(),
        pool: None,
        pool_argument,
        end_methods: end_methods.map(|list| list.into_iter().map(str::to_owned).collect()),
        rollback_on_dispose: false,
        client_property: None,
    }
}

#[test]
fn transaction_factory_options_validate_and_normalize() {
    let compiled = compile_options(&Options {
        transaction_helpers: vec![TransactionHelperOption {
            module: "./src/db.ts".to_owned(),
            export: "runWithTransaction".to_owned(),
            callback_argument: 1,
            pool_argument: None,
        }],
        transaction_factories: vec![
            factory("./src/db.ts", "beginTransaction", None, None),
            factory(
                "src/custom.ts",
                "startTx",
                Some(0),
                Some(vec![" finish ", "abort", "finish"]),
            ),
        ],
        ..Default::default()
    })
    .expect("valid factory options");

    let mut named = factory("src/db.ts", "begin", None, None);
    named.pool = Some("  primary ".into());
    let factories = compile_transaction_factories("held", std::slice::from_ref(&named)).unwrap();
    assert_eq!(
        factories.values().next().unwrap().pool.as_deref(),
        Some("primary")
    );
    named.pool = Some(" ".into());
    let error = compile_transaction_factories("held", &[named]).unwrap_err();
    assert!(error.to_string().contains("pool must be non-empty"));

    let default_factory = compiled
        .lookup_transaction_factory("src/db.ts", "beginTransaction")
        .expect("default factory lookup");
    assert_eq!(default_factory.end_methods, vec!["commit", "rollback"]);
    assert_eq!(default_factory.pool_argument, None);

    let custom = compiled
        .lookup_transaction_factory("./src/custom.ts", "startTx")
        .expect("custom factory lookup");
    assert_eq!(custom.end_methods, vec!["abort", "finish"]);
    assert_eq!(custom.pool_argument, Some(0));

    let empty_mod = Options {
        transaction_factories: vec![factory(" ", "beginTransaction", None, None)],
        ..Default::default()
    };
    assert!(compile_options(&empty_mod).is_err());

    let dup = Options {
        transaction_factories: vec![
            factory("./src/db.ts", "beginTransaction", None, None),
            factory("src/db.ts", "beginTransaction", Some(0), None),
        ],
        ..Default::default()
    };
    assert!(compile_options(&dup).is_err());

    let empty_end = Options {
        transaction_factories: vec![factory(
            "src/db.ts",
            "beginTransaction",
            None,
            Some(vec![" "]),
        )],
        ..Default::default()
    };
    assert!(compile_options(&empty_end).is_err());

    assert_eq!(
        normalize_end_methods("rule", Some(&[])).unwrap(),
        Vec::<String>::new()
    );
}

#[test]
fn transaction_factory_disposal_and_client_property_are_optional() {
    let entry = |yaml: &str| -> TransactionFactoryOption {
        serde_yaml::from_str(&format!("{{module: src/db.ts, export: begin{yaml}}}")).unwrap()
    };
    let compiled = compile_transaction_factories("some-rule", &[entry("")]).unwrap();
    let plain = &compiled[&("src/db.ts".to_owned(), "begin".to_owned())];
    assert!(!plain.rollback_on_dispose);
    assert_eq!(plain.client_property, None);

    let compiled = compile_transaction_factories(
        "some-rule",
        &[entry(", rollbackOnDispose: true, clientProperty: client")],
    )
    .unwrap();
    let full = &compiled[&("src/db.ts".to_owned(), "begin".to_owned())];
    assert!(full.rollback_on_dispose);
    assert_eq!(full.client_property.as_deref(), Some("client"));

    let error =
        compile_transaction_factories("some-rule", &[entry(", clientProperty: ' '")]).unwrap_err();
    assert!(error.to_string().contains("some-rule"), "{error}");
    assert!(error.to_string().contains("clientProperty"), "{error}");
}
