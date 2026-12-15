use super::Relations;
use sqlparser::ast::{Ident, ObjectName, ObjectNamePart, ObjectNamePartFunction, Visitor};
#[test]
fn identifier_proof_ignores_dialect_function_object_names() {
    let mut relations = Relations::default();
    let name = ObjectName(vec![ObjectNamePart::Function(ObjectNamePartFunction {
        name: Ident::new("identifier"),
        args: Vec::new(),
    })]);
    assert!(relations.pre_visit_relation(&name).is_continue());
    assert!(relations.names.is_empty());
}
