use super::{PathOrigin, Projector};
use oxc_ast::{
    ast::{CallExpression, Expression},
    AstKind,
};

impl<'a> Projector<'a, '_> {
    pub(super) fn imported_getter(&self, call: &CallExpression<'a>) -> Option<PathOrigin> {
        if call.span.start < self.call_offset {
            return None;
        }
        self.getter_binding(call)?;
        Some(PathOrigin {
            getter: Some(call.span.start),
            ..PathOrigin::unknown()
        })
    }

    fn getter_binding(&self, call: &CallExpression<'a>) -> Option<oxc_semantic::SymbolId> {
        if !call.arguments.is_empty() || call.optional {
            return None;
        }
        let Expression::Identifier(id) = call.callee.get_inner_expression() else {
            return None;
        };
        let symbol = self.binding_symbol(id)?;
        let declaration = self.semantic.scoping().symbol_declaration(symbol);
        let AstKind::ImportSpecifier(import) = self.semantic.nodes().kind(declaration) else {
            return None;
        };
        (!import.import_kind.is_type()).then_some(symbol)
    }

    /// Keep the call offset separately from diagnostic capture hints. Derived
    /// paths and alternatives can carry the same hint without preserving identity.
    pub(in super::super) fn getter_argument(&mut self, value: &Expression<'a>) -> Option<u32> {
        let Expression::Identifier(id) = value.get_inner_expression() else {
            return None;
        };
        let Expression::CallExpression(call) = self.const_init(id)?.get_inner_expression() else {
            return None;
        };
        let symbol = self.getter_binding(call)?;
        let scope = self.semantic.scoping();
        if scope.get_resolved_reference_ids(symbol).len() > 256
            || scope
                .get_resolved_references(symbol)
                .any(|r| r.flags().is_write())
        {
            return None;
        }
        Some(call.span.start)
    }

    pub(in super::super) fn returns_temp_string(
        &mut self,
        body: &oxc_ast::ast::FunctionBody<'a>,
    ) -> bool {
        use oxc_ast::ast::Statement;
        let [prefix @ .., Statement::ReturnStatement(ret)] = body.statements.as_slice() else {
            return false;
        };
        let Some(Expression::Identifier(id)) =
            ret.argument.as_ref().map(Expression::get_inner_expression)
        else {
            return false;
        };
        let Some(Expression::CallExpression(call)) =
            self.const_init(id).map(Expression::get_inner_expression)
        else {
            return false;
        };
        call.span.start >= body.span.start
            && !call.optional
            && call.arguments.len() == 1
            && call.arguments[0].as_expression().is_some()
            && self.temp_factory_result(call.callee.get_inner_expression())
                == Some(super::temp_factories::TempReturn::Directory)
            && prefix.iter().all(|stmt| {
                matches!(
                    stmt,
                    Statement::VariableDeclaration(_) | Statement::ExpressionStatement(_)
                )
            })
    }
}
