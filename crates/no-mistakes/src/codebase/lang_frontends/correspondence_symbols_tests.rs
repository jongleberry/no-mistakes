use super::correspondence_symbols::{java, php};

#[test]
fn java_keeps_identifier_receivers_and_drops_call_receivers() {
    let source = r#"
class A {
    void run(java.util.List<String> items) {
        Outer$Inner.field.call();
        items.get(0).name.length();
        Registry.lookup(items);
        java.util.Map.Entry<String, String> entry = null;
    }
}
"#;
    let symbols = java(source).expect("symbols");
    for name in [
        "Outer$Inner.field",
        "Registry",
        "java.util.List",
        "java.util.Map.Entry",
    ] {
        assert!(symbols.references.contains(name), "{name}: {symbols:?}");
    }
    assert!(
        !symbols.references.iter().any(|name| name.contains('(')),
        "{symbols:?}"
    );
}

#[test]
fn php_tracks_namespaces_imports_and_inheritance() {
    let source = r#"<?php
namespace Plain;

use App\Support\Imported;
use function App\Support\helper;
use App\Support\{Grouped, Other as Renamed};

class Widget extends Base implements Contract {}
interface Marker {}
trait Mixin {}
enum Kind {}

function build() {
    new Imported();
    new Local();
    new \Full\Name\Thing();
    Other::run();
    Renamed::run();
    Local::CONSTANT;
    Local::$property;
}

namespace Braced {
    use Vendor\Lib;
    class Inner extends \Vendor\Parent {}
    function make() { return new Lib(); }
}
"#;
    let symbols = php(source).expect("symbols");
    for name in [
        "plain.widget",
        "plain.marker",
        "plain.mixin",
        "plain.kind",
        "braced.inner",
    ] {
        assert!(symbols.declarations.contains(name), "{name}: {symbols:?}");
    }
    for name in [
        "plain.local",
        "plain.other",
        "full.name.thing",
        "vendor.parent",
    ] {
        assert!(symbols.references.contains(name), "{name}: {symbols:?}");
    }
    assert!(
        !symbols.references.contains("plain.imported"),
        "{symbols:?}"
    );
    assert!(!symbols.references.contains("braced.lib"), "{symbols:?}");
}

#[test]
fn php_resolves_relative_and_unprefixed_qualified_names() {
    let source = "<?php\nnamespace Acme;\nuse Lib\\Tool;\nnew namespace\\Widget();\nnew Domain\\Item();\nnew Tool\\Part();\n";
    let symbols = php(source).expect("symbols");
    assert!(symbols.references.contains("acme.widget"), "{symbols:?}");
    assert!(
        symbols.references.contains("acme.domain.item"),
        "{symbols:?}"
    );
    assert!(
        !symbols.references.contains("acme.tool.part"),
        "{symbols:?}"
    );
}

#[test]
fn php_global_code_without_namespace_uses_bare_names() {
    let symbols = php("<?php\nclass Plain {}\nnew Other();\n").expect("symbols");
    assert!(symbols.declarations.contains("plain"));
    assert!(symbols.references.contains("other"));
}

#[test]
fn php_implemented_interfaces_are_references() {
    let source = "<?php\nnamespace Acme;\nclass WidgetTest implements Widget {}\n";
    let symbols = php(source).expect("symbols");
    assert!(symbols.references.contains("acme.widget"), "{symbols:?}");
}

#[test]
fn php_function_imports_do_not_shadow_class_names() {
    let source = "<?php\nnamespace Other;\nuse function Acme\\Widget;\nnew Widget();\n";
    let symbols = php(source).expect("symbols");
    assert!(symbols.references.contains("other.widget"), "{symbols:?}");
}

#[test]
fn php_phpunit_mock_targets_match_named_class_parameters_only() {
    let source = r#"<?php
namespace Market;
class MockTest extends \PHPUnit\Framework\TestCase {
    public function testTargets(): void {
        $this->createMock('Orchard\PositionalMock');
        $this->getMockBuilder('Orchard\PositionalBuilder');
        $this->createStub('Orchard\PositionalStub');
        $this->createPartialMock('Orchard\PositionalPartial', ['run']);
        $this->createMock(originalClassName: 'Orchard\NamedMock');
        $this->createMock(type: 'Orchard\NamedMockType');
        $this->createStub(originalClassName: 'Orchard\NamedStub');
        $this->createStub(type: 'Orchard\NamedStubType');
        $this->getMockBuilder(className: 'Orchard\NamedBuilder');
        $this->createPartialMock(methods: ['run'], originalClassName: 'Orchard\NamedPartial');
        $this->createPartialMock(methods: ['run'], type: 'Orchard\NamedPartialType');
        $this->createPartialMock(methods: 'Orchard\WrongMethods');
        $this->createMock(className: 'Orchard\WrongMockParam');
        $this->getMockBuilder(originalClassName: 'Orchard\WrongBuilderParam');
        $this->createStub(other: 'Orchard\WrongOtherParam');
        $this->createMock("Orchard\nectar");
        $this->createMock(type: "Orchard\x41pple");
        $this->createStub("Orchard\\$fruit");
    }
}
"#;
    let symbols = php(source).expect("symbols");
    let mocks = &symbols.php_classes[0].mocks;
    let targets = [
        "orchard.positionalmock",
        "orchard.positionalbuilder",
        "orchard.positionalstub",
        "orchard.positionalpartial",
        "orchard.namedmock",
        "orchard.namedmocktype",
        "orchard.namedstub",
        "orchard.namedstubtype",
        "orchard.namedbuilder",
        "orchard.namedpartial",
        "orchard.namedpartialtype",
    ];
    assert_eq!(mocks.len(), targets.len(), "{mocks:?}");
    for expected in targets {
        assert!(mocks.contains(expected), "{expected}: {mocks:?}");
    }
    for rejected in [
        "orchard.wrongmethods",
        "orchard.wrongmockparam",
        "orchard.wrongbuilderparam",
        "orchard.wrongotherparam",
        "orchard.nectar",
        "orchard.x41pple",
    ] {
        assert!(!mocks.contains(rejected), "{rejected}: {mocks:?}");
    }
}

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
        "glint.flame.heat",
        "glint.flame.warmth",
        "glint.multi.one",
        "glint.multi.two",
        "glint.group.alpha",
        "glint.group.sub.beta",
        "glint.group.min",
        "glint.group.sub.max",
        "glint.mixed.ignite",
        "glint.mixed.spark",
    ] {
        assert!(
            symbols.php_value_imports.contains(expected),
            "missing value import {expected}: {symbols:?}"
        );
        assert!(
            !symbols.php_imports.contains(expected),
            "value import leaked into php_imports: {expected}: {symbols:?}"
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
        "glint.flame.direct_const",
        "glint.alias.aliased_const",
        "demo.local_const",
    ] {
        assert!(
            symbols.php_value_references.contains(expected),
            "missing value ref {expected}: {symbols:?}"
        );
        assert!(
            !symbols.references.contains(expected),
            "value ref leaked into references: {expected}: {symbols:?}"
        );
    }
}
