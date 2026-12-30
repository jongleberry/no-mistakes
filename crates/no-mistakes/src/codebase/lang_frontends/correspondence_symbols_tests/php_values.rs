use super::php;

mod imports;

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

#[AttrName, \Demo\OtherAttr]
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
    assert!(symbols.php_const_references.is_empty(), "{symbols:?}");
    for rejected in [
        "prop",
        "obj",
        "x",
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
