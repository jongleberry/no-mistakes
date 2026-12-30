// no-mistakes-disable-file test-correspondence: unit tests for jsdoc/normalize.rs
use super::normalize::normalize_jsdoc_type;

#[test]
fn normalize_jsdoc_handles_outer_and_inner_modifiers() {
    assert_eq!(
        normalize_jsdoc_type("...import(\"./a\").Foo"),
        "import(\"./a\").Foo"
    );
    assert_eq!(
        normalize_jsdoc_type("?import(\"./a\").Foo"),
        "import(\"./a\").Foo"
    );
    assert_eq!(
        normalize_jsdoc_type("!import(\"./a\").Foo"),
        "import(\"./a\").Foo"
    );
    assert_eq!(
        normalize_jsdoc_type("import(\"./a\").Foo="),
        "import(\"./a\").Foo"
    );
    assert_eq!(
        normalize_jsdoc_type("Array.<import(\"./a\").Foo>"),
        "Array<import(\"./a\").Foo>"
    );
    assert_eq!(
        normalize_jsdoc_type("{ a: *, b: ?, c: !string, d: ?number, e: string= }"),
        "{ a: any, b: unknown, c: string, d: number, e: string }"
    );
    assert_eq!(
        normalize_jsdoc_type("(x: string) => void"),
        "(x: string) => void"
    );
}

#[test]
fn normalize_jsdoc_handles_closure_function_types() {
    assert_eq!(
        normalize_jsdoc_type(
            "function(new: import(\"./a\").A, import(\"./b\").B=, ...*): !import(\"./c\").C"
        ),
        "((_new: import(\"./a\").A, _p1: import(\"./b\").B, _p2: any) => import(\"./c\").C)"
    );
    assert_eq!(normalize_jsdoc_type("function()"), "(() => any)");
    assert_eq!(normalize_jsdoc_type("myfunction()"), "myfunction()");
}
