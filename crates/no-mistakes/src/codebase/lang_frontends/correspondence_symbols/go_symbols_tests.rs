use super::go_names;
use crate::codebase::lang_frontends::facts::SubjectSymbols;

fn go(source: &str) -> Option<SubjectSymbols> {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_go::LANGUAGE.into())
        .expect("compatible Go grammar");
    go_names(&parser.parse(source, None)?, source)
}

#[test]
fn go_requires_a_package_clause() {
    assert!(go("").is_none());
    assert!(go("func orphan() {}").is_none());
}

const RECEIVER_AND_BLANK: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../test-cases/rules/test-correspondence/go-scope-regressions/receiver_and_blank.go"
));

#[test]
fn go_generic_receiver_type_parameters_are_local_to_the_method() {
    let symbols = go(RECEIVER_AND_BLANK).expect("symbols");
    assert!(
        !symbols.references.contains("ReceiverElement"),
        "{symbols:?}"
    );
    assert!(!symbols.references.contains("OtherReceiver"));
    assert!(symbols.references.contains("receiverBox"), "{symbols:?}");
}

#[test]
fn go_blank_identifiers_are_neither_declarations_nor_references() {
    let symbols = go(RECEIVER_AND_BLANK).expect("symbols");
    assert!(!symbols.declarations.contains("_"));
    assert!(!symbols.references.contains("_"));
    assert!(symbols.declarations.contains("use"));
}

#[test]
fn go_separates_declarations_locals_and_references() {
    let source = r#"
package demo

import "fmt"

type Widget struct{}

var Global = helper()

const Limit = 1

func run(items []int, w Widget, args ...string) (int, error) {
    total := 0
    for i, v := range items {
        total += v + i
    }
    for range items {
    }
    var local int = Limit
    if x := compute(local); x > 0 {
        return x, nil
    }
    fn := func(y int) int { return y + total }
    _ = fn
    switch kind := any(w).(type) {
    case Widget:
        _ = kind
    }
    fmt.Println(Global, undeclared.Field, args[0])
    return len(items), nil
}
"#;
    let symbols = go(source).expect("symbols");
    assert_eq!(symbols.namespace, "demo");
    for name in ["Widget", "Global", "Limit", "run"] {
        assert!(symbols.declarations.contains(name), "{name}: {symbols:?}");
    }
    for name in ["total", "local", "fn"] {
        assert!(!symbols.declarations.contains(name), "{name}: {symbols:?}");
        assert!(!symbols.references.contains(name), "{name}: {symbols:?}");
    }
    for name in ["helper", "compute", "fmt", "undeclared"] {
        assert!(symbols.references.contains(name), "{name}: {symbols:?}");
    }
}

#[test]
fn go_scopes_declarations_and_operands_follow_the_grammar() {
    let source = r#"
package demo

func run(n int, ch chan int) {
    var callback func(typed int)
    _ = callback
    switch bound := any(n).(type) {
    case int:
        _ = bound
    }
    sliced(values[:])
    select {
    case received := <-ch:
        _ = received
    }
    switch n {
    case 0:
        clause := func() int { return 0 }
        _ = clause()
    default:
        _ = clause()
    }
    _ = typed()
}
"#;
    let symbols = go(source).expect("symbols");
    for name in ["typed", "values", "clause"] {
        assert!(symbols.references.contains(name), "{name}: {symbols:?}");
    }
    for name in ["bound", "received"] {
        assert!(!symbols.references.contains(name), "{name}: {symbols:?}");
    }
}

#[test]
fn go_type_parameters_bind_and_compound_assignments_reference() {
    let source = r#"
package demo

func identity[bound any](value bound) bound { return value }

func run() {
    counter += 1
}
"#;
    let symbols = go(source).expect("symbols");
    assert!(symbols.references.contains("counter"), "{symbols:?}");
    assert!(!symbols.references.contains("bound"), "{symbols:?}");
}

#[test]
fn go_parameter_bindings_start_at_the_function_body() {
    let source = "package demo\n\nfunc use(widget widget) { _ = widget }\n";
    let symbols = go(source).expect("symbols");
    assert!(symbols.references.contains("widget"), "{symbols:?}");
    let shadowed = "package demo\n\nfunc use(widget int) { _ = widget }\n";
    assert!(!go(shadowed).expect("symbols").references.contains("widget"));
}

#[test]
fn go_generic_type_parameters_do_not_reference_package_types() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/test-correspondence/frontends/go/generic_test.go"
    ));
    let symbols = go(source).expect("symbols");
    assert!(symbols.declarations.contains("Container"));
    assert!(symbols.declarations.contains("Alias"));
    assert!(!symbols.references.contains("generic"), "{symbols:?}");
}

#[test]
fn go_type_switch_case_type_is_not_shadowed_by_alias() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/test-correspondence/go-scope-regressions/switch_case_type.go"
    ));
    let symbols = go(source).expect("symbols");
    assert!(symbols.references.contains("SwitchGuard"), "{symbols:?}");
}

#[test]
fn go_select_receive_assignment_references_its_left_side() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/test-correspondence/frontends/go/receive_test.go"
    ));
    let symbols = go(source).expect("symbols");
    assert!(symbols.references.contains("receive"), "{symbols:?}");
}

#[test]
fn go_range_assignment_references_its_left_side() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/test-correspondence/frontends/go/assign_test.go"
    ));
    assert!(go(source).expect("symbols").references.contains("assigned"));
}

#[test]
fn go_type_switch_alias_binds_only_case_bodies() {
    let guard = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/test-correspondence/go-scope-regressions/switch_guard.go"
    ));
    assert!(go(guard).expect("symbols").references.contains("target"));
    let body = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/test-correspondence/go-scope-regressions/switch_body.go"
    ));
    assert!(!go(body).expect("symbols").references.contains("target"));
}

#[test]
fn go_function_local_types_are_scoped_to_their_function() {
    let source =
        "package demo\nfunc run() {\n\ttype local struct{}\n\tvar value local\n\t_ = value\n}\n";
    let symbols = go(source).expect("symbols");
    assert!(symbols.declarations.contains("run"), "{symbols:?}");
    assert!(!symbols.declarations.contains("local"), "{symbols:?}");
    assert!(!symbols.references.contains("local"), "{symbols:?}");
}
