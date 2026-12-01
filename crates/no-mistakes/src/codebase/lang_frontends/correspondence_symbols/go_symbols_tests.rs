use super::go;

#[test]
fn go_requires_a_package_clause() {
    assert!(go("").is_none());
    assert!(go("func orphan() {}").is_none());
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
