use super::php;

#[test]
fn php_tracks_function_and_const_imports_apart_from_class_imports() {
    let source = r#"<?php
namespace Demo;

use function Glint\Flame\spark;
use function Glint\Flame\flash as glow;
use const Glint\Flame\HEAT;
use const Glint\Flame\WARMTH as TEMP;
use function Glint\Multi\one, Glint\Multi\two;
use function Glint\Group\{alpha, Sub\beta as b};
use const Glint\Group\{MIN, Sub\MAX};
use Glint\Mixed\{Wick, function ignite, const SPARK};
use Glint\Alias as A;
USE FUNCTION Glint\Upper\up_fn;
USE CONST Glint\Upper\UP_CONST;

function run() {
    \Glint\Flame\direct_call();
    A\aliased_call();
    namespace\local_call();
    $x = \Glint\Flame\DIRECT_CONST;
    return [A\ALIASED_CONST, namespace\LOCAL_CONST];
}
"#;
    let symbols = php(source).expect("symbols");
    for expected in [
        "glint.flame.spark",
        "glint.flame.flash",
        "glint.multi.one",
        "glint.multi.two",
        "glint.group.alpha",
        "glint.group.sub.beta",
        "glint.mixed.ignite",
        "glint.upper.up_fn",
    ] {
        assert!(
            symbols.php_function_imports.contains(expected),
            "missing function import {expected}: {symbols:?}"
        );
        assert!(
            !symbols.php_imports.contains(expected),
            "function import leaked into php_imports: {expected}: {symbols:?}"
        );
    }
    for expected in [
        "glint.flame.heat",
        "glint.flame.warmth",
        "glint.group.min",
        "glint.group.sub.max",
        "glint.mixed.spark",
        "glint.upper.up_const",
    ] {
        assert!(
            symbols.php_const_imports.contains(expected),
            "missing const import {expected}: {symbols:?}"
        );
        assert!(
            !symbols.php_imports.contains(expected),
            "const import leaked into php_imports: {expected}: {symbols:?}"
        );
    }
    assert!(
        symbols.php_imports.contains("glint.mixed.wick"),
        "{symbols:?}"
    );
    assert!(symbols.php_imports.contains("glint.alias"), "{symbols:?}");
    for expected in [
        "glint.flame.direct_call",
        "glint.alias.aliased_call",
        "demo.local_call",
    ] {
        assert!(
            symbols.php_function_references.contains(expected),
            "missing function ref {expected}: {symbols:?}"
        );
        assert!(
            !symbols.references.contains(expected),
            "function ref leaked into references: {expected}: {symbols:?}"
        );
    }
    for expected in [
        "glint.flame.direct_const",
        "glint.alias.aliased_const",
        "demo.local_const",
    ] {
        assert!(
            symbols.php_const_references.contains(expected),
            "missing const ref {expected}: {symbols:?}"
        );
        assert!(
            !symbols.references.contains(expected),
            "const ref leaked into references: {expected}: {symbols:?}"
        );
    }
}

#[test]
fn php_tracks_function_and_const_declarations_and_define() {
    let source = r#"<?php
namespace Harbor;

function make_lamp() {}
if (!function_exists('Harbor\\fallback_lamp')) {
    function fallback_lamp() {}
}

const LAMP_TTL = 30, EXTRA_TTL = OTHER_TTL;
define('Harbor\\DEFINED_TTL', 120);
\define(constant_name: "GlobalDefined", value: 1);
define($dynamic_name, 2);

class Holder {
    const CLASS_CONST = 1;
    public function method_name() {}
}
"#;
    let symbols = php(source).expect("symbols");
    for expected in ["harbor.make_lamp", "harbor.fallback_lamp"] {
        assert!(
            symbols.php_function_declarations.contains(expected),
            "missing func decl {expected}: {symbols:?}"
        );
    }
    assert!(
        !symbols
            .php_function_declarations
            .contains("harbor.method_name"),
        "{symbols:?}"
    );
    for expected in [
        "harbor.lamp_ttl",
        "harbor.extra_ttl",
        "harbor.defined_ttl",
        "globaldefined",
    ] {
        assert!(
            symbols.php_const_declarations.contains(expected),
            "missing const decl {expected}: {symbols:?}"
        );
    }
    assert!(
        !symbols
            .php_const_declarations
            .contains("harbor.class_const"),
        "class const leaked into namespace const decls: {symbols:?}"
    );
    assert_eq!(
        symbols.php_const_fallbacks.get("harbor.other_ttl"),
        Some(&"other_ttl".to_string()),
        "{symbols:?}"
    );
}

#[test]
fn php_records_unqualified_fallbacks_without_false_const_positions() {
    let source = r#"<?php
namespace Tests;

use function Harbor\imported_fn;
use const Harbor\IMPORTED_CONST;

#[AttrName]
class Sample extends BaseClass implements Marker {
    public int $prop = PROP_DEFAULT;
    public const OWN = 1;

    public function run(int $x = PARAM_DEFAULT, $obj = null) {
        imported_fn();
        fallback_fn();
        \global_fn();
        $v = IMPORTED_CONST;
        $w = FALLBACK_CONST;
        $obj->PROP_READ;
        $obj->method_call();
        Foo::CLASS_CONST;
        return helper(label: ARG_CONST);
    }
}
"#;
    let symbols = php(source).expect("symbols");
    assert_eq!(
        symbols.php_function_fallbacks.get("tests.fallback_fn"),
        Some(&"fallback_fn".to_string()),
        "{symbols:?}"
    );
    assert!(
        !symbols
            .php_function_fallbacks
            .contains_key("tests.imported_fn"),
        "{symbols:?}"
    );
    assert!(
        symbols.php_function_references.contains("global_fn"),
        "{symbols:?}"
    );
    for expected in [
        "prop_default",
        "param_default",
        "fallback_const",
        "arg_const",
    ] {
        assert_eq!(
            symbols
                .php_const_fallbacks
                .get(&format!("tests.{expected}")),
            Some(&expected.to_string()),
            "missing const fallback {expected}: {symbols:?}"
        );
    }
    for rejected in [
        "attrname",
        "baseclass",
        "marker",
        "own",
        "imported_const",
        "prop_read",
        "method_call",
        "class_const",
        "label",
        "foo",
        "int",
    ] {
        assert!(
            !symbols
                .php_const_fallbacks
                .contains_key(&format!("tests.{rejected}")),
            "false const fallback {rejected}: {symbols:?}"
        );
    }
}
