use super::super::Links;
use super::{Comparisons, Shape};
use oxc_ast::ast::Statement;
use std::path::PathBuf;
use std::rc::Rc;

#[test]
fn shared_array_elements_compare_once_per_distinct_pair() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/performance/annotation-shared-record-dag/pair-array/root.mts");
    let source = std::fs::read_to_string(&path).unwrap();
    no_mistakes_core::ast::with_program(&path, &source, |program, _| {
        let semantic = oxc_semantic::SemanticBuilder::new().build(program).semantic;
        let mut links = Links::default();
        for statement in &program.body {
            if let Statement::VariableDeclaration(declaration) = statement {
                for binding in &declaration.declarations {
                    links.record(binding, semantic.scoping());
                }
            }
        }
        let shape = |name: &str| {
            links
                .shapes
                .iter()
                .find(|(id, _)| semantic.scoping().symbol_name(**id) == name)
                .map(|(_, shape)| shape.clone())
                .unwrap()
        };
        let mut seen = Comparisons::default();
        let left = shape("a24");
        let right = shape("b24");
        assert!(left.agrees(&right, &mut seen));
        assert_eq!(seen.len(), 25);
        let Shape::Object(fields) = shape("h").element() else {
            panic!("lost common shape")
        };
        assert_eq!(fields.len(), 2);
        let (Shape::Object(x), Shape::Object(y)) = (&fields["x"], &fields["y"]) else {
            panic!("lost nested records")
        };
        assert!(Rc::ptr_eq(x, y));
    })
    .unwrap();
}

#[test]
fn common_fields_require_complete_equivalence() {
    let array = |item| Shape::Array(Rc::new(item));
    let object = |item| {
        Shape::Object(Rc::new(
            [("items".into(), array(item)), ("ok".into(), Shape::Scalar)].into(),
        ))
    };
    let left = object(Shape::Scalar);
    let right = object(Shape::Unknown);
    let same = left.clone().common(left.clone());
    let (Shape::Object(a), Shape::Object(b)) = (&left, same) else {
        panic!()
    };
    assert!(Rc::ptr_eq(a, &b));
    let common = left.common(right);
    assert!(common.field("ok").scalar());
    assert!(matches!(common.field("items"), Shape::Unknown));
    assert!(array(Shape::Scalar)
        .common(array(Shape::Scalar))
        .element()
        .scalar());
    assert!(matches!(
        array(Shape::Scalar).common(array(Shape::Unknown)),
        Shape::Unknown
    ));
}
