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
    assert_eq!(by_name(&functions, "outerWithCallbacks::helper"), 2);
    assert_eq!(by_name(&functions, "assignedArrow"), 3);
    assert_eq!(by_name(&functions, "obj::run"), 2);
    assert_eq!(by_name(&functions, "obj::alt"), 3);
    assert_eq!(by_name(&functions, "Service::handle"), 2);
    assert_eq!(by_name(&functions, "Service::field"), 2);
    assert_eq!(by_name(&functions, "overloaded"), 2);
    assert_eq!(by_name(&functions, "leftScope::helper"), 2);
    assert_eq!(by_name(&functions, "rightScope::helper"), 2);
    assert_eq!(by_name(&functions, "outerWithComputedMethod"), 2);
    assert_eq!(
        by_name(
            &functions,
            "outerWithComputedMethod::Dynamic::flag ? \"a\" : \"b\""
        ),
        1
    );
    assert_eq!(
        functions.iter().filter(|f| f.name == "overloaded").count(),
        1
    );
    let callback = functions
        .iter()
        .find(|f| f.name == "outerWithCallbacks::arrow#1")
        .expect("arrow callback must be recorded separately");
    assert_eq!(callback.complexity, 2);
    insta::assert_snapshot!(
        "ts_nested_functions",
        serde_json::to_string_pretty(&functions).unwrap()
    );
}

#[test]
fn ts_line_terminators_support_cr_crlf_and_unicode_separators() {
    let source = "function a() {}\rfunction b() {}\r\nfunction c() {}\u{2028}function d() {}\u{2029}function e() {}";
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty());
    let functions = collect_ts_complexity(
        &parsed.program,
        source,
        "terminators.ts",
        ComplexityOptions::default(),
    );
    let lines: Vec<(&str, u32, u32)> = functions
        .iter()
        .map(|f| (f.name.as_str(), f.start_line, f.end_line))
        .collect();
    assert_eq!(
        lines,
        vec![
            ("a", 1, 1),
            ("b", 2, 2),
            ("c", 3, 3),
            ("d", 4, 4),
            ("e", 5, 5),
        ]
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
    assert_eq!(by_name(&functions, "let_else_branch"), 2);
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
        .find(|f| f.name == "outer_with_nested_and_closure::closure#1")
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

#[test]
fn ts_member_decorators_and_block_local_duplicates_are_tracked_distinctly() {
    let source = r#"
class Decorated {
  @dec((x: boolean) => (x ? 1 : 0))
  prop = 1;

  @dec((z: boolean) => (z || false ? 1 : 0))
  method() { return 1; }
}

function outer(flag: boolean, a: boolean, b: boolean, c: boolean) {
  if (flag) {
    const helper = () => a && b && c;
    return helper();
  } else {
    const helper = () => a || b;
    return helper();
  }
}
"#;
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let functions = collect_ts_complexity(
        &parsed.program,
        source,
        "decorators_and_blocks.ts",
        ComplexityOptions::default(),
    );
    assert_eq!(by_name(&functions, "Decorated::arrow#1"), 2);
    assert_eq!(by_name(&functions, "Decorated::arrow#2"), 3);
    assert_eq!(by_name(&functions, "Decorated::method"), 1);
    let helpers = functions
        .iter()
        .filter(|f| f.name.starts_with("outer::helper#"))
        .collect::<Vec<_>>();
    assert_eq!(
        helpers.iter().map(|f| f.complexity).collect::<Vec<_>>(),
        [3, 2]
    );
    assert_ne!(helpers[0].name, helpers[1].name);

    let rust_blocks = r#"
fn outer(flag: bool, a: bool, b: bool) -> bool {
    if flag {
        fn helper(x: bool, y: bool) -> bool { x && y }
        helper(a, b)
    } else {
        fn helper(x: bool) -> bool { x }
        helper(a)
    }
}

fn paren_wildcards(x: i32, flag: bool) -> i32 {
    match x {
        1 => 10,
        (_) if flag => 20,
        ((_)) => 0,
    }
}
"#;
    let rust_fns = collect_rust_complexity(rust_blocks, "blocks.rs").unwrap();
    let helpers = rust_fns
        .iter()
        .filter(|f| f.name.starts_with("outer::helper#"))
        .collect::<Vec<_>>();
    assert_eq!(
        helpers.iter().map(|f| f.complexity).collect::<Vec<_>>(),
        [2, 1]
    );
    assert_ne!(helpers[0].name, helpers[1].name);
    assert_eq!(by_name(&rust_fns, "paren_wildcards"), 3);

    let collision_src = r#"
const obj = {
  "f#1"() { return 1; },
  f() { return 2; },
  f() { return 3; },
};
"#;
    let parsed_col = Parser::new(&allocator, collision_src, SourceType::ts()).parse();
    assert!(parsed_col.diagnostics.is_empty());
    let col_fns = collect_ts_complexity(
        &parsed_col.program,
        collision_src,
        "collision.ts",
        ComplexityOptions::default(),
    );
    let mut col_names: Vec<&str> = col_fns.iter().map(|f| f.name.as_str()).collect();
    col_names.sort();
    assert_eq!(col_names.len(), 3);
    assert!(col_names.contains(&"obj::f#1"));
    assert!(col_names.windows(2).all(|pair| pair[0] != pair[1]));

    let ts_shapes = r#"
let uninit: number;
const { a } = { a: (x: boolean) => (x ? 1 : 0) };
const AnonClass = class { m() { return 1; } };
function makeClass() {
  return class { run() { return 1; } };
}
class Props {
  empty?: number;
  nested = { go() { return 1; } };
}
const wrappedArrow = ((() => 1) as (() => number)) satisfies (() => number);
const nonNullFn = ((x: boolean) => (x ? 1 : 0))!;
const instFn = (<T>(x: T) => x)<number>;
const angleFn = <(() => number)>(function () { return 1; });
const namedFn = function explicit() { return 1; };
const bare = [function () { return 1; }];
"#;
    let parsed_shapes = Parser::new(&allocator, ts_shapes, SourceType::ts()).parse();
    assert!(
        parsed_shapes.diagnostics.is_empty(),
        "{:?}",
        parsed_shapes.diagnostics
    );
    let shape_fns = collect_ts_complexity(
        &parsed_shapes.program,
        ts_shapes,
        "shapes.ts",
        ComplexityOptions::default(),
    );
    assert_eq!(by_name(&shape_fns, "a"), 2);
    assert_eq!(by_name(&shape_fns, "AnonClass::m"), 1);
    assert_eq!(by_name(&shape_fns, "makeClass::class#1::run"), 1);
    assert_eq!(by_name(&shape_fns, "Props::nested::go"), 1);
    assert_eq!(by_name(&shape_fns, "wrappedArrow"), 1);
    assert_eq!(by_name(&shape_fns, "nonNullFn"), 2);
    assert_eq!(by_name(&shape_fns, "instFn"), 1);
    assert_eq!(by_name(&shape_fns, "angleFn"), 1);
    assert_eq!(by_name(&shape_fns, "namedFn::explicit"), 1);
    assert_eq!(by_name(&shape_fns, "bare::anon#1"), 1);

    let rust_shapes = r#"
mod ext;
mod inline_mod {
    pub fn inner(flag: bool) -> i32 {
        if flag { 1 } else { 0 }
    }
}
trait Marker { fn mark(&self) -> i32; }
struct Boxed;
impl Marker for &Boxed {
    fn mark(&self) -> i32 { 1 }
}
impl Marker for (i32, i32) {
    fn mark(&self) -> i32 { 2 }
}
"#;
    let rust_shape_fns = collect_rust_complexity(rust_shapes, "shapes.rs").unwrap();
    assert_eq!(by_name(&rust_shape_fns, "inline_mod::inner"), 2);
    assert_eq!(by_name(&rust_shape_fns, "Boxed::mark"), 1);
    assert_eq!(by_name(&rust_shape_fns, "impl::mark"), 1);
}

#[test]
fn ts_instance_field_initializers_are_isolated_and_optional_private_fields_count() {
    let source = r#"
function makeClass(flag: boolean) {
  return class {
    value = flag ? 1 : 0;
    accessor computed = flag ? 1 : 0;
    accessor handler = (x: boolean) => (x ? 1 : 0);
    nested = { go(x: boolean) { return x ? 1 : 0; } };
  };
}
function makeKeyed(flag: boolean) {
  return class {
    [flag ? "a" : "b"] = 1;
  };
}
function makeStatic(flag: boolean) {
  return class {
    static value = flag ? 1 : 0;
  };
}
class Secret {
  #x = 1;
  read(o?: Secret): number;
  read(o?: Secret) {
    return o?.#x ?? this.#x;
  }
}
namespace OuterNs {
  export function direct(flag: boolean) {
    return flag ? 1 : 0;
  }
  export namespace InnerNs {
    export class Worker {
      run(flag: boolean) {
        return flag ? 1 : 0;
      }
    }
  }
}
namespace Dotted.Deep {
  export function check(a: boolean, b: boolean) {
    return a && b;
  }
}
"#;
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);

    let off = collect_ts_complexity(
        &parsed.program,
        source,
        "fields_and_private.ts",
        ComplexityOptions {
            count_optional_chaining: false,
        },
    );
    assert_eq!(by_name(&off, "makeClass"), 1);
    assert_eq!(by_name(&off, "makeClass::class#1::handler"), 2);
    assert_eq!(by_name(&off, "makeClass::class#1::nested::go"), 2);
    assert_eq!(by_name(&off, "makeKeyed"), 2);
    assert_eq!(by_name(&off, "makeStatic"), 2);
    assert_eq!(by_name(&off, "Secret::read"), 2);
    assert_eq!(by_name(&off, "OuterNs::direct"), 2);
    assert_eq!(by_name(&off, "OuterNs::InnerNs::Worker::run"), 2);
    assert_eq!(by_name(&off, "Dotted::Deep::check"), 2);

    let on = collect_ts_complexity(
        &parsed.program,
        source,
        "fields_and_private.ts",
        ComplexityOptions {
            count_optional_chaining: true,
        },
    );
    assert_eq!(by_name(&on, "Secret::read"), 3);
}

#[test]
fn rust_const_and_static_items_do_not_leak_into_enclosing_function() {
    let source = r#"
fn with_const_and_static(flag: bool) -> usize {
    const VALUE: usize = {
        fn const_helper(x: bool) -> usize {
            if x { 1 } else { 0 }
        }
        if true { const_helper(true) } else { 0 }
    };
    static S: usize = if true { 2 } else { 0 };
    enum LocalEnum { A = if true { 1 } else { 0 } }
    struct WithDefault<const N: usize = { if true { 1 } else { 2 } }>;
    struct Assoc<T: Trait<N = { fn assoc_hidden(x: bool) { if x {} } if true { 1 } else { 2 } }>>(T);
    let inline_const = const { if true { 3 } else { 0 } };
    let arr: [usize; if true { 1 } else { 2 }] = [if flag { 1 } else { 0 }; if true { 1 } else { 2 }];
    let _typed: Vec<usize> = Vec::new();
    let _generic = make::<{ if true { 1 } else { 2 } }>();
    let runtime = if flag { VALUE } else { S + inline_const + arr[0] + LocalEnum::A as usize };
    runtime
}

fn outer_sig(_: [(); { fn hidden(x: bool) { if x {} } 0 }]) {
    let _ = |_: [(); { fn hidden_c(x: bool) { if x {} } 0 }]| 1;
}
"#;
    let fns = collect_rust_complexity(source, "const_items.rs").unwrap();
    assert_eq!(by_name(&fns, "with_const_and_static"), 3);
    assert_eq!(by_name(&fns, "with_const_and_static::const_helper"), 2);
    assert_eq!(by_name(&fns, "with_const_and_static::assoc_hidden"), 2);
    assert_eq!(by_name(&fns, "outer_sig"), 1);
    assert_eq!(by_name(&fns, "outer_sig::hidden"), 2);
    assert_eq!(by_name(&fns, "outer_sig::closure#1"), 1);
    assert_eq!(by_name(&fns, "outer_sig::closure#1::hidden_c"), 2);
}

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
