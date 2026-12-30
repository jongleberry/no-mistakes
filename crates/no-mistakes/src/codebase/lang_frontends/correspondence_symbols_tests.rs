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

mod php_values;
