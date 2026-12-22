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
        pool_argument,
        end_methods: end_methods.map(|list| list.into_iter().map(str::to_owned).collect()),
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
        normalize_end_methods(Some(&[])).unwrap(),
        Vec::<String>::new()
    );
}
