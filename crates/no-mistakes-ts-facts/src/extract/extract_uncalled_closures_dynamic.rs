use oxc_ast::ast::Expression;
use oxc_ast_visit::{walk, Visit};

pub(super) fn callee_runs_dynamic_code(expr: &Expression<'_>) -> bool {
    struct Finder {
        found: bool,
    }
    impl<'a> Visit<'a> for Finder {
        fn visit_identifier_reference(&mut self, id: &oxc_ast::ast::IdentifierReference<'a>) {
            if is_dynamic_name(id.name.as_str()) {
                self.found = true;
            }
        }

        fn visit_static_member_expression(
            &mut self,
            member: &oxc_ast::ast::StaticMemberExpression<'a>,
        ) {
            if is_dynamic_name(member.property.name.as_str()) {
                self.found = true;
                return;
            }
            walk::walk_static_member_expression(self, member);
        }

        fn visit_computed_member_expression(
            &mut self,
            member: &oxc_ast::ast::ComputedMemberExpression<'a>,
        ) {
            if computed_key_can_run_dynamic_code(&member.expression) {
                self.found = true;
                return;
            }
            walk::walk_computed_member_expression(self, member);
        }
    }
    let mut finder = Finder { found: false };
    finder.visit_expression(expr);
    finder.found
}

fn is_dynamic_name(name: &str) -> bool {
    name == "eval" || name == "Function"
}

fn computed_key_can_run_dynamic_code(key: &Expression<'_>) -> bool {
    match crate::syntax_helpers::unwrap_ts_wrappers(key) {
        Expression::StringLiteral(lit) => lit.value.as_str().is_none_or(is_dynamic_name),
        Expression::TemplateLiteral(template)
            if template.expressions.is_empty() && template.quasis.len() == 1 =>
        {
            template.quasis[0]
                .value
                .cooked
                .as_ref()
                .and_then(|value| value.as_str())
                .is_none_or(is_dynamic_name)
        }
        Expression::NumericLiteral(_)
        | Expression::BigIntLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::NullLiteral(_) => false,
        _ => true,
    }
}
