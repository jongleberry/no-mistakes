use no_mistakes_ts_facts::fx::FxHashSet;
use oxc_ast::{
    ast::{BindingPattern, ObjectMethodKind},
    AstKind,
};
use oxc_semantic::{NodeId, Semantic};

/// Prove a function is only stored by following its aliases and enclosing
/// literals. A call or unknown use anywhere keeps its body in the analysis.
pub(in crate::test_flow) fn only_stored(node: NodeId, semantic: &Semantic<'_>) -> bool {
    let nodes = semantic.nodes();
    let mut pending = vec![node];
    let mut seen = FxHashSet::default();
    while let Some(mut current) = pending.pop() {
        let binding = loop {
            if let AstKind::Function(function) = nodes.kind(current) {
                if function.is_declaration() {
                    break function.id.as_ref().and_then(|id| id.symbol_id.get());
                }
            }
            match nodes.parent_kind(current) {
                AstKind::VariableDeclarator(decl) => {
                    let BindingPattern::BindingIdentifier(id) = &decl.id else {
                        return false;
                    };
                    break id.symbol_id.get();
                }
                AstKind::CallExpression(call)
                    if crate::test_flow::syntax::console_method(call, semantic).is_some() =>
                {
                    break None
                }
                AstKind::ObjectMethodProperty(method)
                    if method.kind == ObjectMethodKind::Method => {}
                AstKind::ObjectProperty(_)
                | AstKind::ObjectExpression(_)
                | AstKind::ArrayExpression(_)
                | AstKind::ParenthesizedExpression(_)
                | AstKind::TSAsExpression(_)
                | AstKind::TSSatisfiesExpression(_)
                | AstKind::TSNonNullExpression(_) => {}
                _ => return false,
            }
            current = nodes.parent_id(current);
        };
        if let Some(symbol) = binding {
            if seen.insert(symbol) {
                pending.extend(semantic.symbol_references(symbol).map(|r| r.node_id()));
            }
        }
    }
    true
}

pub(super) fn bind_receiver<'a, 'ast>(
    call: &'a super::CallExpression<'ast>,
) -> Option<&'a super::Expression<'ast>> {
    use super::Expression;
    match call.callee.get_inner_expression() {
        Expression::StaticMemberExpression(member) if member.property.name == "bind" => {
            Some(&member.object)
        }
        Expression::ComputedMemberExpression(member)
            if super::members::computed_key(member) == Some("bind") =>
        {
            Some(&member.object)
        }
        _ => None,
    }
}

/// Only a function receiver makes bind a deferred call. A custom method
/// named bind may execute its arguments immediately.
pub(super) fn function_bind<'ast>(
    call: &super::CallExpression<'ast>,
    syntax: &super::Syntax<'_, 'ast>,
) -> bool {
    bind_receiver(call).is_some_and(|receiver| known_function(receiver, syntax))
}

pub(super) fn known_function<'ast>(
    mut receiver: &super::Expression<'ast>,
    syntax: &super::Syntax<'_, 'ast>,
) -> bool {
    use super::Expression;
    let mut seen = FxHashSet::default();
    loop {
        let id = match receiver.get_inner_expression() {
            Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => {
                return true
            }
            Expression::Identifier(id) => id,
            _ => return false,
        };
        let Some(symbol) = syntax.symbol(id) else {
            return false;
        };
        if !seen.insert(symbol)
            || !syntax
                .semantic
                .scoping()
                .symbol_redeclarations(symbol)
                .is_empty()
        {
            return false;
        }
        match syntax.semantic.symbol_declaration(symbol).kind() {
            AstKind::Function(function) => return function.body.is_some(),
            AstKind::VariableDeclarator(decl)
                if matches!(decl.id, BindingPattern::BindingIdentifier(_)) =>
            {
                let Some(init) = &decl.init else {
                    return false;
                };
                receiver = init;
            }
            _ => return false,
        }
    }
}

impl<'ast> super::References<'_, '_, 'ast> {
    // Arguments may merely store a return value. A callee, tag or constructor
    // executes it. Only bind gives us a known target for a returned function.
    pub(super) fn invoke_target(&mut self, target: &super::Expression<'ast>) {
        use super::Expression;
        // Creating a generator initializes the arguments but leaves its
        // body suspended until an iterator consumer advances it.
        if let Expression::FunctionExpression(func) = target.get_inner_expression() {
            if func.generator {
                oxc_ast_visit::Visit::visit_formal_parameters(self, &func.params);
                return;
            }
        }
        // A member on the result of a factory is also a returned target.
        // Keep ordinary member selection intact for literal receivers.
        let mut receiver = target.get_inner_expression();
        while let Some(member) = receiver.as_member_expression() {
            receiver = member.object().get_inner_expression();
        }
        if let Expression::CallExpression(factory) = receiver {
            if known_function(&factory.callee, self.syntax) {
                self.facts.references.invokes_inline = true;
                self.facts.operations.invokes_inline = true;
                return;
            }
        }
        match target.get_inner_expression() {
            Expression::CallExpression(call) if bind_receiver(call).is_none() => {
                self.facts.references.invokes_inline = true;
                self.facts.operations.invokes_inline = true;
            }
            Expression::ConditionalExpression(choice) => {
                self.invoke_target(&choice.consequent);
                self.invoke_target(&choice.alternate);
            }
            Expression::LogicalExpression(choice) => {
                self.invoke_target(&choice.left);
                self.invoke_target(&choice.right);
            }
            Expression::SequenceExpression(seq) => {
                if let Some(last) = seq.expressions.last() {
                    self.invoke_target(last);
                }
            }
            _ => self.record_target(target),
        }
    }
}
