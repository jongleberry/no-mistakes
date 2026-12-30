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
