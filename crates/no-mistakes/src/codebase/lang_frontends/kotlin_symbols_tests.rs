use super::collect;

const SOURCE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../test-cases/rules/test-correspondence/kotlin-scope-regressions/symbol_collection.kt"
));

#[test]
fn collects_namespace_imports_functions_and_unbound_calls() {
    let symbols = collect(SOURCE).expect("symbols");
    assert_eq!(symbols.namespace, "com.example.app");
    assert_eq!(
        symbols.imports.get("Alias"),
        Some(&("com.example.lib".to_owned(), "Other".to_owned()))
    );
    assert_eq!(
        symbols.imports.get("Helper"),
        Some(&("com.example.lib".to_owned(), "Helper".to_owned()))
    );
    assert!(symbols.star_imports.contains("com.example.star"));
    assert!(symbols.functions.contains("exported"));
    assert!(!symbols.functions.contains("hidden"));
    assert!(!symbols.functions.contains("extension"));
    for name in ["compute", "helper", "topLevel"] {
        assert!(symbols.calls.contains(name), "{name}: {symbols:?}");
    }
    assert!(!symbols.calls.contains("local"), "{symbols:?}");
    assert!(symbols.type_references.contains("Own"), "{symbols:?}");
    assert!(!symbols.type_references.contains("Foreign"), "{symbols:?}");
}

#[test]
fn source_without_declarations_has_empty_symbols() {
    let symbols = collect("").expect("symbols");
    assert!(symbols.namespace.is_empty());
    assert!(symbols.imports.is_empty());
}

#[test]
fn local_classes_shadow_constructor_calls() {
    let source = "package example\nfun check() {\n    class Local\n    Local()\n}\nfun other() { Local() }\n";
    let symbols = collect(source).expect("symbols");
    assert!(symbols.calls.contains("Local"), "{symbols:?}");
    let shadowed = "package example\nfun check() {\n    class Local\n    Local()\n}\n";
    assert!(!collect(shadowed).expect("symbols").calls.contains("Local"));
}

#[test]
fn kotlin_types_receivers_and_scopes_follow_the_grammar() {
    let source = r#"
package example

class WidgetTest {
    val value: example.Widget<Int> = build()
    fun <Parameter> echo(item: Parameter): Parameter = item
    fun check() { check(Subject.value() == 4) }
}
class Helper(val compute: () -> Int)
fun other() { compute() }
"#;
    let symbols = collect(source).expect("symbols");
    for name in ["Widget", "Subject"] {
        assert!(
            symbols.type_references.contains(name),
            "{name}: {symbols:?}"
        );
    }
    assert!(
        !symbols.type_references.contains("Parameter"),
        "{symbols:?}"
    );
    assert!(symbols.calls.contains("compute"), "{symbols:?}");
}

#[test]
fn annotations_do_not_hide_public_functions() {
    let source = "package example\n\n@Deprecated(\"Use private helper instead\")\nfun compute() = 4\n\nprivate fun hidden() = 1\n";
    let symbols = collect(source).expect("symbols");
    assert!(symbols.functions.contains("compute"), "{symbols:?}");
    assert!(!symbols.functions.contains("hidden"), "{symbols:?}");
}

#[test]
fn private_top_level_functions_shadow_star_imports() {
    let source = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-cases/rules/test-correspondence/frontends/kotlin/src/test/kotlin/example/PrivateFunctionTest.kt"));
    let symbols = collect(source).expect("symbols");
    assert!(!symbols.functions.contains("privateScore"));
    assert!(!symbols.calls.contains("privateScore"));
}

#[test]
fn qualified_types_are_visible_behind_same_named_type_parameters() {
    let source = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-cases/rules/test-correspondence/frontends/kotlin/src/test/kotlin/example/QualifiedParameterTest.kt"));
    assert!(collect(source)
        .expect("symbols")
        .type_references
        .contains("QualifiedParameter"));
}

#[test]
fn annotated_kotlin_types_keep_unqualified_and_qualified_references() {
    let source = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-cases/rules/test-correspondence/frontends/kotlin/src/test/kotlin/example/AnnotatedTypeTest.kt"));
    let symbols = collect(source).expect("symbols");
    assert!(symbols.type_references.contains("AnnotatedType"));
    assert!(symbols.type_references.contains("AnnotatedQualified"));
}

const CALL_SCOPES: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-cases/rules/test-correspondence/kotlin-scope-regressions/constructor_and_function_scopes.kt"));

#[test]
fn anonymous_function_parameters_do_not_escape_to_the_enclosing_function() {
    let symbols = collect(CALL_SCOPES).expect("symbols");
    assert!(!symbols.calls.contains("anonymousOnly"));
    assert!(symbols.calls.contains("anonymousReach"));
}

#[test]
fn secondary_constructor_parameters_do_not_hide_calls_in_other_members() {
    let symbols = collect(CALL_SCOPES).expect("symbols");
    assert!(!symbols.calls.contains("secondaryOnly"));
    assert!(symbols.calls.contains("secondaryReach"));
}

#[test]
fn kotlin_setter_parameters_bind_only_inside_their_setters() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/test-correspondence/kotlin-scope-regressions/setter_scope.kt"
    ));
    let symbols = collect(source).expect("symbols");
    assert!(!symbols.calls.contains("setterOnly"));
    assert!(symbols.calls.contains("setterReach"));
}

#[test]
fn ordinary_primary_constructor_parameters_are_bound_only_during_initialization() {
    let symbols = collect(CALL_SCOPES).expect("symbols");
    assert!(!symbols.calls.contains("initializeOnly"));
    assert!(!symbols.calls.contains("delegateOnly"));
    assert!(!symbols.calls.contains("propertyOnly"));
    assert!(symbols.calls.contains("memberReach"));
}

#[test]
fn class_bindings_shadow_type_references_and_values_do_not() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/test-correspondence/kotlin-scope-regressions/classifier_scope.kt"
    ));
    let symbols = collect(source).expect("symbols");
    assert!(!symbols.type_references.contains("LocalType"));
    assert!(!symbols.type_references.contains("BlockType"));
    assert!(symbols.type_references.contains("ValueType"));
}

#[test]
fn destructuring_and_loop_bindings_start_after_their_initializers() {
    let source = "package example\nfun check() {\n    val (compute, ignored) = Pair(compute(), 0)\n    for (other in listOf(other())) { other() }\n}\n";
    let symbols = collect(source).expect("symbols");
    for name in ["compute", "other"] {
        assert!(symbols.calls.contains(name), "{name}: {symbols:?}");
    }
    let shadowed = "package example\nfun check() {\n    val (compute, ignored) = Pair(1, 0)\n    compute()\n}\n";
    assert!(!collect(shadowed)
        .expect("symbols")
        .calls
        .contains("compute"));
}

#[test]
fn enum_members_shadow_package_functions_before_their_declaration() {
    let source = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-cases/rules/test-correspondence/frontends/kotlin/src/test/kotlin/example/EnumShadowTest.kt"));
    assert!(!collect(source)
        .expect("symbols")
        .calls
        .contains("enumScore"));
}

#[test]
fn catch_parameter_shadows_only_inside_its_catch() {
    let shadowed = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-cases/rules/test-correspondence/frontends/kotlin/src/test/kotlin/example/CatchShadowTest.kt"));
    assert!(!collect(shadowed)
        .expect("symbols")
        .type_references
        .contains("CatchValue"));
    let outside = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-cases/rules/test-correspondence/frontends/kotlin/src/test/kotlin/example/CatchOutsideTest.kt"));
    assert!(collect(outside)
        .expect("symbols")
        .calls
        .contains("OutsideValue"));
}

#[test]
fn do_while_bindings_cover_condition_but_not_nested_or_outer_scopes() {
    let shadow = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-cases/rules/test-correspondence/frontends/kotlin/src/test/kotlin/example/DoWhileShadowTest.kt"));
    assert!(!collect(shadow).expect("symbols").calls.contains("loopFlag"));
    let nested = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-cases/rules/test-correspondence/frontends/kotlin/src/test/kotlin/example/DoWhileNestedTest.kt"));
    assert!(collect(nested)
        .expect("symbols")
        .calls
        .contains("nestedFlag"));
    let initializer = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-cases/rules/test-correspondence/kotlin-scope-regressions/do_while_initializer.kt"));
    assert!(collect(initializer)
        .expect("symbols")
        .calls
        .contains("initialFlag"));
    let after = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/test-correspondence/kotlin-scope-regressions/do_while_after.kt"
    ));
    assert!(collect(after).expect("symbols").calls.contains("afterFlag"));
}

#[test]
fn kotlin_package_and_import_paths_keep_their_segments() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/lang-frontends/name-resolution/Labels.kt"
    ));
    let symbols = collect(source).unwrap();
    insta::assert_debug_snapshot!((symbols.namespace, symbols.imports, symbols.star_imports));
}
