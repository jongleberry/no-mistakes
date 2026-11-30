use super::*;

#[test]
fn anonymous_symbol_names_survive_inserted_lines_above() {
    let ts_before = read_fixture("ts_nested_functions.ts");
    let ts_shifted = format!("\n\n\n{ts_before}");
    let allocator = Allocator::default();
    let parse_names = |src: &str| -> Vec<String> {
        let parsed = Parser::new(&allocator, src, SourceType::ts()).parse();
        assert!(parsed.diagnostics.is_empty());
        collect_ts_complexity(
            &parsed.program,
            src,
            "shifted.ts",
            ComplexityOptions::default(),
        )
        .into_iter()
        .map(|f| f.name)
        .collect()
    };
    assert_eq!(parse_names(&ts_before), parse_names(&ts_shifted));

    let rs_before = read_fixture("rust_decision_points.rs");
    let rs_shifted = format!("\n\n\n{rs_before}");
    let rs_names = |src: &str| -> Vec<String> {
        collect_rust_complexity(src, "shifted.rs")
            .unwrap()
            .into_iter()
            .map(|f| f.name)
            .collect()
    };
    assert_eq!(rs_names(&rs_before), rs_names(&rs_shifted));
}

#[test]
fn rust_macro_arguments_and_declarations_use_source_spans() {
    let functions = collect_rust_complexity(
        &read_fixture("rust_macro_and_spans.rs"),
        "rust_macro_and_spans.rs",
    )
    .unwrap();
    let actual = functions
        .iter()
        .map(|function| (function.start_line, function.end_line, function.complexity))
        .collect::<Vec<_>>();
    assert_eq!(actual, [(3, 5, 2), (11, 13, 2), (18, 20, 1)]);
}

#[test]
fn rust_opaque_macro_returns_an_analysis_error() {
    let error = collect_rust_complexity(
        &read_fixture("rust_opaque_macro.rs"),
        "rust_opaque_macro.rs",
    )
    .unwrap_err();
    assert_eq!(error.span().start().line, 2);
    assert_eq!(error.to_string(), "could not analyze Rust macro arguments");
}

#[test]
fn rust_opaque_macros_preserve_understood_functions() {
    let report = no_mistakes_metrics::collect_rust_complexity_report(
        &read_fixture("rust_opaque_macro.rs"),
        "rust_opaque_macro.rs",
    )
    .unwrap();
    assert_eq!(report.opaque_macro_locations, [(2, 20)]);
    assert_eq!(report.functions.len(), 1);
    assert_eq!(report.functions[0].name, "understood");
    assert_eq!(report.functions[0].complexity, 2);
}

#[test]
fn ts_decorated_method_starts_at_its_signature() {
    let functions = parse_ts("decorated-method.ts", ComplexityOptions::default());
    let method = functions
        .iter()
        .find(|function| function.name == "Handler::handle")
        .unwrap();
    assert_eq!(
        (method.start_line, method.end_line, method.complexity),
        (4, 6, 2)
    );
}

#[test]
fn inserting_a_same_named_sibling_preserves_existing_keys() {
    let before = parse_ts("sibling-before.ts", ComplexityOptions::default());
    let after = parse_ts("sibling-after.ts", ComplexityOptions::default());
    assert_eq!(before.len(), 2);
    assert_eq!(after.len(), 3);
    for original in before {
        assert_eq!(by_name(&after, &original.name), original.complexity);
    }
}

#[test]
fn rust_trait_methods_include_the_trait_in_their_identity() {
    let functions = collect_rust_complexity(
        &read_fixture("rust_trait_methods.rs"),
        "rust_trait_methods.rs",
    )
    .unwrap();
    assert_eq!(functions.len(), 4);
    assert_eq!(by_name(&functions, "<Value as Debug>::fmt"), 1);
    assert_eq!(
        by_name(&functions, "<Value as ::std::fmt::Display>::fmt"),
        1
    );
    assert_eq!(by_name(&functions, "Value::fmt"), 1);
    assert_eq!(by_name(&functions, "<Other as Debug>::fmt"), 1);
}

#[test]
fn generated_keys_preserve_explicit_callable_names() {
    let functions = parse_ts("reserved-callable-key.ts", ComplexityOptions::default());
    assert_eq!(functions.len(), 4);
    assert_eq!(by_name(&functions, "obj::f#2862062324a1f8b6"), 1);
    let shared = functions
        .iter()
        .filter(|function| function.name == "obj::f#2862062324a1f8b6#")
        .collect::<Vec<_>>();
    assert_eq!(shared.len(), 2);
    assert!(shared.iter().all(|function| function.complexity == 1));
}
