use super::CallbackParamFinder;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, CallExpression, Expression, ObjectPropertyKind,
};

impl CallbackParamFinder<'_, '_> {
    pub(super) fn args_track_handle(&self, args: &[Argument<'_>]) -> bool {
        self.any_arg(args, Self::expr_tracks_handle)
    }

    fn any_arg(
        &self,
        args: &[Argument<'_>],
        pred: impl Fn(&Self, &Expression<'_>) -> bool,
    ) -> bool {
        args.iter().any(|arg| match arg {
            Argument::SpreadElement(spread) => pred(self, &spread.argument),
            _ => arg.as_expression().is_some_and(|expr| pred(self, expr)),
        })
    }

    pub(super) fn expr_tracks_handle(&self, expr: &Expression<'_>) -> bool {
        let mut current = expr.get_inner_expression();
        while let Expression::AwaitExpression(awaited) = current {
            current = awaited.argument.get_inner_expression();
        }
        match current {
            Expression::Identifier(id) => self.ident_tracked(id),
            Expression::StaticMemberExpression(member) => self.expr_tracks_handle(&member.object),
            Expression::ComputedMemberExpression(member) => self.expr_tracks_handle(&member.object),
            Expression::CallExpression(call) => self.call_tracks_handle(call),
            Expression::NewExpression(new_expr) => self.args_track_handle(&new_expr.arguments),
            other => self.nested_tracks_handle(other),
        }
    }

    pub(super) fn expr_is_constructed(&self, expr: &Expression<'_>) -> bool {
        let mut current = expr.get_inner_expression();
        while let Expression::AwaitExpression(awaited) = current {
            current = awaited.argument.get_inner_expression();
        }
        match current {
            Expression::NewExpression(new_expr) => self.args_track_handle(&new_expr.arguments),
            Expression::CallExpression(call)
                if super::builtins::forwards_handle_call(call, self.semantic) =>
            {
                self.any_arg(&call.arguments, Self::expr_is_constructed)
            }
            Expression::Identifier(id) => self.ident_in(id, &self.constructed),
            _ => false,
        }
    }

    fn ident_in(
        &self,
        id: &oxc_ast::ast::IdentifierReference<'_>,
        set: &no_mistakes_ts_facts::fx::FxHashSet<oxc_semantic::SymbolId>,
    ) -> bool {
        id.reference_id
            .get()
            .and_then(|ref_id| self.semantic.scoping().get_reference(ref_id).symbol_id())
            .is_some_and(|sym| set.contains(&sym))
    }

    fn ident_tracked(&self, id: &oxc_ast::ast::IdentifierReference<'_>) -> bool {
        self.ident_in(id, &self.tracked)
    }

    fn call_tracks_handle(&self, call: &CallExpression<'_>) -> bool {
        if super::builtins::forwards_handle_call(call, self.semantic)
            && self.args_track_handle(&call.arguments)
        {
            return true;
        }
        let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
            return false;
        };
        let name = member.property.name.as_str();
        (crate::test_flow::LOCATORS.contains(&name)
            || crate::test_flow::evaluate::handles::is_handle_producer(name))
            && self.expr_tracks_handle(&member.object)
    }

    fn nested_tracks_handle(&self, expr: &Expression<'_>) -> bool {
        match expr {
            Expression::ArrayExpression(array) => self.array_tracks_handle(&array.elements),
            Expression::ObjectExpression(object) => self.object_tracks_handle(&object.properties),
            Expression::ConditionalExpression(choice) => [&choice.consequent, &choice.alternate]
                .into_iter()
                .any(|branch| self.expr_tracks_handle(branch)),
            Expression::LogicalExpression(logical) => [&logical.left, &logical.right]
                .into_iter()
                .any(|side| self.expr_tracks_handle(side)),
            _ => false,
        }
    }

    fn array_tracks_handle(&self, elements: &[ArrayExpressionElement<'_>]) -> bool {
        elements.iter().any(|el| match el {
            ArrayExpressionElement::SpreadElement(spread) => {
                self.expr_tracks_handle(&spread.argument)
            }
            _ => el
                .as_expression()
                .is_some_and(|inner| self.expr_tracks_handle(inner)),
        })
    }

    fn object_tracks_handle(&self, properties: &[ObjectPropertyKind<'_>]) -> bool {
        properties.iter().any(|prop| match prop {
            ObjectPropertyKind::ObjectProperty(prop) => self.expr_tracks_handle(&prop.value),
            ObjectPropertyKind::SpreadProperty(prop) => self.expr_tracks_handle(&prop.argument),
            ObjectPropertyKind::MethodProperty(_) => false,
        })
    }
}
