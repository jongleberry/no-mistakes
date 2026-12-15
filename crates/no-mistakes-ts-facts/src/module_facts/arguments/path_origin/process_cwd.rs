//! The process module and global can expose the same mutable receiver.
use super::{member_mutations::member_assignment_target, process_global, Projector};
use oxc_ast::{
    ast::{BindingPattern, Expression, UnaryOperator},
    AstKind,
};
use oxc_semantic::{AstNode, AstNodes, NodeId, SymbolId};
use oxc_span::GetSpan;
use oxc_syntax::reference::Reference;

impl<'a> Projector<'a, '_> {
    pub(super) fn node_process_cwd(&mut self, expression: &Expression<'a>) -> bool {
        let Expression::Identifier(id) = expression.get_inner_expression() else {
            return false;
        };
        let receiver = process_global(self.semantic, expression)
            || self
                .binding_symbol(id)
                .is_some_and(|symbol| process_object_import(self.process_import_kind(symbol)))
            || self
                .const_init(id)
                .is_some_and(|init| self.process_require(init));
        receiver && self.process_cwd_stable()
    }

    fn process_import_kind(&self, symbol: SymbolId) -> Option<AstKind<'a>> {
        let nodes = self.semantic.nodes();
        let declaration = self.semantic.scoping().symbol_declaration(symbol);
        let AstKind::ImportDeclaration(import) = nodes.parent_kind(declaration) else {
            return None;
        };
        (!import.import_kind.is_type() && process_module(&crate::ast::js_literal(&import.source)))
            .then(|| nodes.kind(declaration))
    }

    fn process_require(&self, expression: &Expression<'a>) -> bool {
        self.global_require_source(expression)
            .is_some_and(|source| process_module(&source))
    }

    fn process_cwd_stable(&mut self) -> bool {
        if let Some(stable) = self.immutable.process_cwd_stable {
            return stable;
        }
        let scoping = self.semantic.scoping();
        let nodes = self.semantic.nodes();
        let stable = scoping
            .root_unresolved_references()
            .get(&oxc_str::Ident::from("process"))
            .is_none_or(|references| {
                references.iter().all(|reference| {
                    process_reference_safe(nodes, scoping.get_reference(*reference))
                })
            })
            && scoping.symbol_ids().all(|symbol| {
                let import = self.process_import_kind(symbol);
                if named_process_import(import, "chdir") {
                    return !self.exported.contains(&symbol.index())
                        && !scoping.get_resolved_references(symbol).any(runtime_reference);
                }
                let declaration = scoping.symbol_declaration(symbol);
                let module_binding = process_object_import(import)
                    || matches!(nodes.kind(declaration), AstKind::VariableDeclarator(binding)
                        if matches!(binding.id, BindingPattern::BindingIdentifier(_))
                            && binding.init.as_ref().is_some_and(|init| self.process_require(init)));
                !module_binding
                    || (!self.exported.contains(&symbol.index())
                        && scoping.get_resolved_references(symbol).all(|reference| {
                            process_reference_safe(nodes, reference)
                        }))
            })
            && nodes.iter().all(|node| {
                !matches!(node.kind(), AstKind::CallExpression(call)
                    if self.global_require_call_source(call).is_some_and(|source| process_module(&source)))
                    || process_require_use_safe(nodes, node.id())
            });
        self.immutable.process_cwd_stable = Some(stable);
        stable
    }
}

fn process_module(source: &str) -> bool {
    matches!(source, "node:process" | "process")
}

fn process_object_import(kind: Option<AstKind<'_>>) -> bool {
    matches!(
        kind,
        Some(AstKind::ImportDefaultSpecifier(_) | AstKind::ImportNamespaceSpecifier(_))
    ) || named_process_import(kind, "default")
}

fn named_process_import(kind: Option<AstKind<'_>>, name: &str) -> bool {
    matches!(kind, Some(AstKind::ImportSpecifier(binding))
        if !binding.import_kind.is_type() && crate::module_facts::modules::name(&binding.imported) == name)
}

fn runtime_reference(reference: &Reference) -> bool {
    let flags = reference.flags();
    flags.is_value() && !flags.is_value_as_type()
}

fn process_reference_safe(nodes: &AstNodes<'_>, reference: &Reference) -> bool {
    !runtime_reference(reference) || process_receiver_use_safe(nodes, reference.node_id())
}

fn receiver_use<'n, 'a>(nodes: &'n AstNodes<'a>, reference: NodeId) -> Option<&'n AstNode<'a>> {
    nodes.ancestors(reference).find(|node| {
        !matches!(
            node.kind(),
            AstKind::ParenthesizedExpression(_)
                | AstKind::TSAsExpression(_)
                | AstKind::TSTypeAssertion(_)
                | AstKind::TSNonNullExpression(_)
                | AstKind::TSSatisfiesExpression(_)
        )
    })
}

fn process_require_use_safe(nodes: &AstNodes<'_>, load: NodeId) -> bool {
    // The symbol audit handles the references of a directly initialized binding.
    matches!(receiver_use(nodes, load).map(AstNode::kind), Some(AstKind::VariableDeclarator(binding))
        if matches!(binding.id, BindingPattern::BindingIdentifier(_)))
        || process_receiver_use_safe(nodes, load)
}

fn process_receiver_use_safe(nodes: &AstNodes<'_>, reference: NodeId) -> bool {
    let Some(access) = receiver_use(nodes, reference) else {
        return false;
    };
    let property = match access.kind() {
        AstKind::StaticMemberExpression(member) => member.property.name.as_str().into(),
        AstKind::ComputedMemberExpression(member) => {
            let Expression::StringLiteral(text) = member.expression.get_inner_expression() else {
                return false;
            };
            crate::ast::js_literal(text)
        }
        AstKind::UnaryExpression(unary) => return unary.operator == UnaryOperator::Typeof,
        _ => return false,
    };
    match property.as_ref() {
        // The namespace's default can expose the mutable process object.
        "default" | "chdir" => false,
        "cwd" => {
            matches!(nodes.parent_kind(access.id()), AstKind::CallExpression(call)
                if call.callee.get_inner_expression().span() == access.kind().span())
                || !member_assignment_target(nodes, access.id())
        }
        _ => true,
    }
}
