use super::{Expression, References};
use oxc_ast::ast::{ObjectMethodKind, ObjectPropertyKind};

impl<'ast> References<'_, '_, 'ast> {
    pub(in crate::test_flow::containers) fn own_getters(
        &mut self,
        properties: &[ObjectPropertyKind<'ast>],
        symbols: bool,
    ) {
        for item in super::super::members::effective_accessors(properties) {
            if let ObjectPropertyKind::MethodProperty(method) = item {
                if method.kind == ObjectMethodKind::Get
                    && (symbols || !self.symbol_key(&method.key))
                {
                    self.method_target(&method.value);
                }
            }
        }
    }
    // Copying enumerable properties reads getters but does not call stored methods.
    pub(super) fn read_spread(&mut self, value: &Expression<'ast>) {
        match value.get_inner_expression() {
            Expression::ConditionalExpression(choice) => {
                self.read_spread(&choice.consequent);
                self.read_spread(&choice.alternate);
            }
            Expression::LogicalExpression(choice) => {
                self.read_spread(&choice.left);
                self.read_spread(&choice.right);
            }
            Expression::SequenceExpression(seq) => {
                if let Some(last) = seq.expressions.last() {
                    self.read_spread(last);
                }
            }
            Expression::ObjectExpression(object) => self.own_getters(&object.properties, true),
            other => self.literal_member(other, None, false),
        }
    }
}

impl References<'_, '_, '_> {
    pub(in crate::test_flow::containers) fn symbol_key(
        &self,
        key: &oxc_ast::ast::PropertyKey<'_>,
    ) -> bool {
        let owner = match key.as_expression().map(Expression::get_inner_expression) {
            Some(Expression::StaticMemberExpression(member))
                if matches!(
                    member.property.name.as_str(),
                    "asyncIterator"
                        | "dispose"
                        | "asyncDispose"
                        | "hasInstance"
                        | "isConcatSpreadable"
                        | "iterator"
                        | "match"
                        | "matchAll"
                        | "replace"
                        | "search"
                        | "species"
                        | "split"
                        | "toPrimitive"
                        | "toStringTag"
                        | "unscopables"
                ) =>
            {
                &member.object
            }
            Some(Expression::CallExpression(call)) => match &call.callee {
                Expression::StaticMemberExpression(member) if member.property.name == "for" => {
                    &member.object
                }
                callee => callee,
            },
            _ => return false,
        };
        matches!(owner, Expression::Identifier(id) if id.name == "Symbol"
            && self.syntax.semantic.is_reference_to_global_variable(id))
    }
}
