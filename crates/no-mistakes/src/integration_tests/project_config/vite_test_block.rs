use crate::integration_tests::test_config::shared::property_key_name;
use oxc_ast::ast::{Expression, ObjectProperty, Program};
use oxc_ast_visit::{walk, Visit};
use std::path::Path;

/// Whether a Vite config writes the nested object Vitest reads. A bare Vite
/// config does not prove that the project uses Vitest.
pub(crate) fn vite_config_has_test_block(path: &Path, source: &str) -> bool {
    crate::integration_tests::runner_config::with_program(path, source, |program, _| {
        let mut visitor = TestBlock(false);
        visitor.visit_program(program);
        visitor.0
    })
    // An unreadable or unparsable config cannot prove absence; leave it to
    // planner discovery to report the gap as inconclusive.
    .unwrap_or(true)
}

struct TestBlock(bool);

impl<'a> Visit<'a> for TestBlock {
    fn visit_object_property(&mut self, property: &ObjectProperty<'a>) {
        if property_key_name(&property.key).as_deref() == Some("test")
            && matches!(&property.value, Expression::ObjectExpression(_))
        {
            self.0 = true;
            return;
        }
        walk::walk_object_property(self, property);
    }

    fn visit_program(&mut self, program: &Program<'a>) {
        if !self.0 {
            walk::walk_program(self, program);
        }
    }
}
