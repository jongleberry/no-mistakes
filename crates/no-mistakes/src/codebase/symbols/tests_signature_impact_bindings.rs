#[test]
fn signature_impact_distinguishes_commonjs_properties_from_local_bindings() {
    for (symbol, names, test) in [
        ("foo", &["foo"][..], "binding-property.test.mts"),
        ("bar", &["bar", "baz"][..], "binding-value.test.mts"),
        ("baz", &["bar", "baz"][..], "binding-value.test.mts"),
    ] {
        let args = impact_file_args("binding-property.cts", symbol, Format::Json);
        let report = impact::collect_report(&args).unwrap();
        assert_eq!(
            report.exports.iter().map(|e| e.symbol.as_str()).collect::<Vec<_>>(),
            names
        );
        assert_eq!(
            report.test_callers.iter().map(|c| c.file.as_str()).collect::<Vec<_>>(),
            [test]
        );
    }
}

#[test]
fn signature_impact_follows_all_export_names_of_one_local_binding() {
    for symbol in ["main", "alternate", "default"] {
        let args = impact_file_args("binding.mts", symbol, Format::Json);
        let report = impact::collect_report(&args).unwrap();
        assert_eq!(report.definition.symbol, symbol);
        assert_eq!(
            report
                .exports
                .iter()
                .map(|e| e.symbol.as_str())
                .collect::<Vec<_>>(),
            ["forwarded", "alternate", "default", "main"]
        );
        assert_eq!(
            report
                .production_callers
                .iter()
                .map(|c| c.file.as_str())
                .collect::<Vec<_>>(),
            ["binding-barrel-reader.mts", "binding-default.mts", "binding-main.mts"]
        );
        assert_eq!(
            report
                .test_callers
                .iter()
                .map(|c| c.file.as_str())
                .collect::<Vec<_>>(),
            ["binding-alias.test.mts"]
        );
        assert_eq!(
            report
                .suggested_tests
                .iter()
                .map(|t| t.file.as_str())
                .collect::<Vec<_>>(),
            ["binding-alias.test.mts"]
        );
    }
}

#[test]
fn type_wrapped_function_initializers_keep_signature_references() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &impact_fixture_root().join("../../asserted-callable/fixture"),
    );
    let mut args = args_for(&root, vec!["ink.ts"], Format::Json);
    args.mode = SymbolsMode::SignatureImpact;
    args.symbol = Some("Ink".to_string());
    let report = impact::collect_report(&args).unwrap();
    for file in ["local.ts", "other.ts"] {
        assert!(report.production_callers.iter().any(|caller| caller.file == file), "{file}");
    }
    for name in ["mix", "gloss", "glaze", "shade", "dip"] {
        assert!(
            report.production_callers.iter().any(|caller| {
                caller.file == "mix.ts" && caller.symbol.as_deref() == Some(name)
            }),
            "{name}"
        );
    }
}
