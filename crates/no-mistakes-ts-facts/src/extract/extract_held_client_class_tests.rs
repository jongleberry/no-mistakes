#[test]
fn eager_class_evaluation_covers_each_runtime_shape() {
    use crate::ast::parse;
    use oxc_allocator::Allocator;
    use oxc_ast::ast::Statement;
    use oxc_span::SourceType;
    use std::path::Path;

    let source = r#"
class Heritage extends Base {}
class StaticBlock { static {} }
class ComputedMethod { [key]() {} }
class DecoratedMethod { @dec method() {} }
class ComputedProperty { [key] = 1; }
class DecoratedProperty { @dec value = 1; }
class StaticProperty { static value = 1; }
class StaticUnknown { static value = read(); }
class StaticWrappedLiteral { static value = (1 as const); }
class InstanceProperty { value = 1; }
class ComputedAccessor { accessor [key] = 1; }
class DecoratedAccessor { @dec accessor value = 1; }
class InstanceAccessor { accessor value = 1; }
class StaticAccessor { static accessor value = 1; }
class StaticUnknownAccessor { static accessor value = read(); }
class IndexSignature { [key: string]: string }
class Plain {}
"#;
    let allocator = Allocator::default();
    let parsed = parse(Path::new("sample.ts"), &allocator, source, SourceType::ts());
    let results = parsed
        .program
        .body
        .iter()
        .map(|stmt| match stmt {
            Statement::ClassDeclaration(class) => {
                super::extract_held_client_class::eager_evaluation_may_throw(class)
            }
            _ => panic!("expected only classes"),
        })
        .collect::<Vec<_>>();
    assert_eq!(
        results,
        [
            true, true, true, true, true, true, false, true, false, false, true, true, false,
            false, true, false, false,
        ]
    );
}
