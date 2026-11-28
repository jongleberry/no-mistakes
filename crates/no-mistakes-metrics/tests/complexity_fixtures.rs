//! Saved-fixture tests verifying hand-checked McCabe complexity counts for TS/JS and Rust.

use no_mistakes_metrics::{
    collect_rust_complexity, collect_ts_complexity, ComplexityOptions, FunctionComplexity,
};
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;
use std::path::PathBuf;

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/metrics/complexity")
        .join(name)
}

fn read_fixture(name: &str) -> String {
    let path = fixture_path(name);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("failed to read fixture {}: {err}", path.display()))
}

fn parse_ts(name: &str, options: ComplexityOptions) -> Vec<FunctionComplexity> {
    let source = read_fixture(name);
    let allocator = Allocator::default();
    let source_type = SourceType::from_path(name).expect("valid TS/JS extension");
    let parsed = Parser::new(&allocator, &source, source_type).parse();
    assert!(
        parsed.diagnostics.is_empty(),
        "parse errors in {name}: {:?}",
        parsed.diagnostics
    );
    collect_ts_complexity(&parsed.program, &source, name, options)
}

fn by_name(functions: &[FunctionComplexity], name: &str) -> u32 {
    functions
        .iter()
        .find(|f| f.name == name)
        .unwrap_or_else(|| panic!("missing function `{name}` in {functions:#?}"))
        .complexity
}

#[test]
fn ts_decision_points_match_hand_checked_counts() {
    let functions = parse_ts("ts_decision_points.ts", ComplexityOptions::default());
    assert_eq!(by_name(&functions, "simple"), 1);
    assert_eq!(by_name(&functions, "ifElseChain"), 3);
    assert_eq!(by_name(&functions, "ternaryAndLogical"), 5);
    assert_eq!(by_name(&functions, "logicalAssign"), 4);
    assert_eq!(by_name(&functions, "switchCases"), 4);
    assert_eq!(by_name(&functions, "allLoops"), 6);
    assert_eq!(by_name(&functions, "tryCatchVsPromiseCatch"), 2);
    assert_eq!(by_name(&functions, "typeOnlySyntax"), 1);
    insta::assert_snapshot!(
        "ts_decision_points",
        serde_json::to_string_pretty(&functions).unwrap()
    );
}

#[test]
fn ts_optional_chaining_respects_configuration() {
    let off = parse_ts(
        "ts_optional_chaining.ts",
        ComplexityOptions {
            count_optional_chaining: false,
        },
    );
    assert_eq!(by_name(&off, "readNested"), 2);
    assert_eq!(by_name(&off, "callOptional"), 1);

    let on = parse_ts(
        "ts_optional_chaining.ts",
        ComplexityOptions {
            count_optional_chaining: true,
        },
    );
    assert_eq!(by_name(&on, "readNested"), 5);
    assert_eq!(by_name(&on, "callOptional"), 3);

    insta::assert_snapshot!(
        "ts_optional_chaining_off",
        serde_json::to_string_pretty(&off).unwrap()
    );
    insta::assert_snapshot!(
        "ts_optional_chaining_on",
        serde_json::to_string_pretty(&on).unwrap()
    );
}

#[test]
fn ts_nested_functions_are_counted_separately() {
    let functions = parse_ts("ts_nested_functions.ts", ComplexityOptions::default());
    assert_eq!(by_name(&functions, "outerWithCallbacks"), 2);
    assert_eq!(by_name(&functions, "helper"), 2);
    assert_eq!(by_name(&functions, "assignedArrow"), 3);
    assert_eq!(by_name(&functions, "run"), 2);
    assert_eq!(by_name(&functions, "alt"), 3);
    assert_eq!(by_name(&functions, "Service::handle"), 2);
    assert_eq!(by_name(&functions, "Service::field"), 2);
    assert_eq!(by_name(&functions, "overloaded"), 2);
    assert_eq!(
        functions.iter().filter(|f| f.name == "overloaded").count(),
        1
    );
    let callback = functions
        .iter()
        .find(|f| f.name.starts_with("arrow@"))
        .expect("arrow callback must be recorded separately");
    assert_eq!(callback.complexity, 2);
    insta::assert_snapshot!(
        "ts_nested_functions",
        serde_json::to_string_pretty(&functions).unwrap()
    );
}

#[test]
fn rust_decision_points_match_hand_checked_counts() {
    let source = read_fixture("rust_decision_points.rs");
    let functions = collect_rust_complexity(&source, "rust_decision_points.rs").unwrap();
    assert_eq!(by_name(&functions, "simple"), 1);
    assert_eq!(by_name(&functions, "if_else_chain"), 3);
    assert_eq!(by_name(&functions, "logical_ops"), 3);
    assert_eq!(by_name(&functions, "loops"), 5);
    assert_eq!(by_name(&functions, "match_arms_and_guards"), 5);
    assert_eq!(by_name(&functions, "match_wildcard"), 3);
    assert_eq!(by_name(&functions, "try_operator"), 3);
    assert_eq!(by_name(&functions, "outer_with_nested_and_closure"), 2);
    assert_eq!(
        by_name(&functions, "outer_with_nested_and_closure::inner_helper"),
        2
    );
    assert_eq!(by_name(&functions, "Engine::run"), 2);
    assert_eq!(by_name(&functions, "Runner::default_run"), 2);
    assert!(functions.iter().all(|f| f.name != "Runner::decl"));
    let filter_closure = functions
        .iter()
        .find(|f| f.name.starts_with("closure@") && f.complexity == 2)
        .expect("filter closure with && must be counted separately");
    assert_eq!(filter_closure.complexity, 2);
    insta::assert_snapshot!(
        "rust_decision_points",
        serde_json::to_string_pretty(&functions).unwrap()
    );
}

#[test]
fn rust_malformed_returns_syn_error() {
    let source = read_fixture("rust_malformed.rs");
    assert!(collect_rust_complexity(&source, "rust_malformed.rs").is_err());
}
