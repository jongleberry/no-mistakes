//! A caller walk discards transformations, so prove every suffix before following it.
use super::{PathOrigin, Projector};
use oxc_ast::ast::Expression;

impl<'a> Projector<'a, '_> {
    pub(in super::super) fn forwarded_glob(
        &mut self,
        expression: &Expression<'a>,
        depth: usize,
    ) -> bool {
        if depth >= 16 {
            return false;
        }
        let call = match expression.get_inner_expression() {
            Expression::Identifier(id) => {
                return self
                    .const_init(id)
                    .is_some_and(|init| self.forwarded_glob(init, depth + 1));
            }
            Expression::CallExpression(call) => call,
            _ => return false,
        };
        // The exact path projection already checked the native binding. A later
        // absolute component of resolve could discard the caller's base.
        let name = match call.callee.get_inner_expression() {
            Expression::Identifier(id) => id.name.as_str(),
            Expression::StaticMemberExpression(member) => member.property.name.as_str(),
            _ => return false,
        };
        if !matches!(name, "join" | "resolve") {
            return false;
        }
        let mut parts = call.arguments.iter();
        matches!(parts.next().and_then(|part| part.as_expression()).map(Expression::get_inner_expression),
            Some(Expression::Identifier(id)) if self.param_origin(id).is_some())
            && parts.all(|part| {
                part.as_expression()
                    .and_then(|value| self.path_text(value, depth + 1))
                    .is_some_and(|text| {
                        !text.starts_with('/')
                            && !text.contains(':')
                            && PathOrigin::is_simple_glob(&text)
                    })
            })
    }
}
