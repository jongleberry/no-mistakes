use super::{unwrap_ts_wrappers, Expression, ScopeVisitor};
use oxc_ast::ast::{
    ArrowFunctionExpression, BlockStatement, CallExpression, FormalParameters, Function,
    IdentifierReference, ObjectProperty, VariableDeclaration,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;

pub(in crate::embedded::walk::transaction) fn end_alias(
    visitor: &mut ScopeVisitor<'_>,
    id: &IdentifierReference<'_>,
    call: &CallExpression<'_>,
) -> Option<Option<std::num::NonZeroU32>> {
    let identity = visitor
        .lookup(id.name.as_str())
        .and_then(|binding| binding.value_identity)?;
    let captured = visitor.transaction_options.aliases.get(&identity)?;
    if captured.callable && !matches!(unwrap_ts_wrappers(&call.callee), Expression::Identifier(_)) {
        return None;
    }
    let identity = visitor.scopes.iter_mut().rev().find_map(|scope| {
        let binding = scope.get_mut(&captured.name)?;
        (binding.value_identity == Some(captured.identity))
            .then(|| binding.value_identity.take())
            .flatten()
    });
    super::super::super::super::transaction_flow::complete_boundary(visitor, call, identity);
    Some(identity)
}

pub(super) fn mutate(visitor: &mut ScopeVisitor<'_>, expression: &Expression<'_>) {
    struct Escape<'a, 'b> {
        visitor: &'a mut ScopeVisitor<'b>,
        shadowed: Vec<Vec<String>>,
        function_frames: Vec<usize>,
    }
    impl Escape<'_, '_> {
        fn is_shadowed(&self, name: &str) -> bool {
            self.shadowed
                .iter()
                .any(|scope| scope.iter().any(|bound| bound == name))
        }
        fn push_function_frame(&mut self, params: &FormalParameters<'_>) {
            let mut names = Vec::new();
            for param in &params.items {
                super::super::super::super::resolve::for_each_bound_name(
                    &param.pattern,
                    &mut |name| names.push(name.to_owned()),
                );
            }
            if let Some(rest) = &params.rest {
                super::super::super::super::resolve::for_each_bound_name(
                    &rest.rest.argument,
                    &mut |name| names.push(name.to_owned()),
                );
            }
            self.function_frames.push(self.shadowed.len());
            self.shadowed.push(names);
        }
        fn pop_function_frame(&mut self) {
            self.shadowed.pop();
            self.function_frames.pop();
        }
    }
    impl<'a> Visit<'a> for Escape<'_, '_> {
        fn visit_expression(&mut self, expr: &Expression<'a>) {
            match expr {
                Expression::BinaryExpression(_) | Expression::UnaryExpression(_) => {}
                Expression::ConditionalExpression(cond) => {
                    self.visit_expression(&cond.consequent);
                    self.visit_expression(&cond.alternate);
                }
                Expression::SequenceExpression(seq) => {
                    if let Some(last) = seq.expressions.last() {
                        self.visit_expression(last);
                    }
                }
                Expression::CallExpression(call)
                    if unwrap_ts_wrappers(&call.callee)
                        .as_member_expression()
                        .is_some_and(|member| {
                            !matches!(
                                member.static_property_name().and_then(|name| name.as_str()),
                                Some("bind" | "call" | "apply")
                            )
                        }) =>
                {
                    self.visit_arguments(&call.arguments);
                }
                _ => walk::walk_expression(self, expr),
            }
        }
        fn visit_object_property(&mut self, prop: &ObjectProperty<'a>) {
            self.visit_expression(&prop.value);
        }
        fn visit_function(&mut self, func: &Function<'a>, _flags: ScopeFlags) {
            self.push_function_frame(&func.params);
            if let Some(body) = &func.body {
                self.visit_function_body(body);
            }
            self.pop_function_frame();
        }
        fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
            self.push_function_frame(&arrow.params);
            self.visit_arrow_function_body(&arrow.body);
            self.pop_function_frame();
        }
        fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
            self.shadowed.push(Vec::new());
            walk::walk_block_statement(self, block);
            self.shadowed.pop();
        }
        fn visit_variable_declaration(&mut self, decl: &VariableDeclaration<'a>) {
            for declarator in &decl.declarations {
                if let Some(init) = &declarator.init {
                    self.visit_expression(init);
                }
                let frame = if decl.kind.is_var() {
                    self.function_frames
                        .last()
                        .copied()
                        .and_then(|index| self.shadowed.get_mut(index))
                } else {
                    self.shadowed.last_mut()
                };
                if let Some(scope) = frame {
                    super::super::super::super::resolve::for_each_bound_name(
                        &declarator.id,
                        &mut |name| scope.push(name.to_owned()),
                    );
                }
            }
        }
        fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
            if !self.is_shadowed(id.name.as_str()) {
                mutate_identifier(self.visitor, id);
            }
        }
    }
    Escape {
        visitor,
        shadowed: Vec::new(),
        function_frames: Vec::new(),
    }
    .visit_expression(expression);
}

fn mutate_identifier(visitor: &mut ScopeVisitor<'_>, id: &IdentifierReference<'_>) {
    if visitor
        .transaction_options
        .option_receiver_reads
        .get_mut()
        .remove(&id.span.start)
    {
        return;
    }
    let Some(identity) = visitor
        .lookup(id.name.as_str())
        .and_then(|binding| binding.value_identity)
    else {
        return;
    };
    let origin = visitor
        .transaction_options
        .aliases
        .get(&identity)
        .map(|captured| captured.identity)
        .unwrap_or(identity);
    visitor.transaction_options.mutated.insert(origin);
}

pub(in crate::embedded::walk::transaction) fn callable(
    visitor: &ScopeVisitor<'_>,
    expression: &Expression<'_>,
) -> bool {
    if visitor.transaction_options.aliases.is_empty() {
        return false;
    }
    let Expression::Identifier(id) = unwrap_ts_wrappers(expression) else {
        return false;
    };
    visitor
        .lookup(id.name.as_str())
        .and_then(|binding| binding.value_identity)
        .and_then(|identity| visitor.transaction_options.aliases.get(&identity))
        .is_some_and(|captured| captured.callable)
}
