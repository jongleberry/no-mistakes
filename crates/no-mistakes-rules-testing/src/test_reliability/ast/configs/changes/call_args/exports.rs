use super::super::super::super::Collector;
use super::super::super::member_path::is_transparent_wrapper;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{AssignmentTarget, Expression, IdentifierReference};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::AssignmentOperator;

pub(in super::super::super) fn is_statement_parent<'ast>(
    mut parents: impl Iterator<Item = AstKind<'ast>>,
) -> bool {
    for parent in parents.by_ref() {
        if is_transparent_wrapper(parent) {
            continue;
        }
        return matches!(parent, AstKind::ExpressionStatement(_));
    }
    false
}

fn is_exact_exports_member(parent: AstKind<'_>, span: Span) -> bool {
    match parent {
        AstKind::StaticMemberExpression(m) => {
            m.object.span() == span && m.property.name == "exports"
        }
        AstKind::ComputedMemberExpression(m) => {
            m.object.span() == span
                && m.static_property_name()
                    .is_some_and(|name| name == "exports")
        }
        _ => false,
    }
}

impl Collector<'_, '_> {
    fn is_exports_assignment_target(&self, target: &AssignmentTarget<'_>) -> bool {
        if matches!(
            target,
            AssignmentTarget::AssignmentTargetIdentifier(id)
                if id.name == "exports" && self.bindings.symbol(id).is_none()
        ) {
            return true;
        }
        let Some(member) = target.as_member_expression() else {
            return false;
        };
        let mut last = member.static_property_name().and_then(|n| n.as_str());
        let mut root = unwrap_ts_wrappers(member.object());
        while let Some(inner) = root.as_member_expression() {
            last = inner.static_property_name().and_then(|n| n.as_str());
            root = unwrap_ts_wrappers(inner.object());
        }
        matches!(
            root,
            Expression::Identifier(id)
                if self.bindings.symbol(id).is_none()
                    && (id.name == "exports" || (id.name == "module" && last == Some("exports")))
        )
    }

    pub(super) fn is_clean_exports_assignment(&self, target: &AssignmentTarget<'_>) -> bool {
        self.is_exports_assignment_target(target) && !self.has_non_direct_exports_use()
    }

    fn has_non_direct_exports_use(&self) -> bool {
        *self.read_constants.non_direct_cjs_exports.get_or_init(|| {
            let scope = self.bindings.semantic.scoping();
            let unresolved = scope.root_unresolved_references();
            let bad = |name, is_module| {
                unresolved.get(name).is_some_and(|refs| {
                    refs.iter().any(|&ref_id| {
                        self.read_constants.record_export_ref_scan();
                        let node_id = scope.get_reference(ref_id).node_id();
                        !self.is_direct_exports_assign(node_id, is_module)
                    })
                })
            };
            bad("module", true) || bad("exports", false)
        })
    }

    fn is_direct_exports_assign(&self, reference: NodeId, is_module: bool) -> bool {
        let nodes = self.bindings.semantic.nodes();
        let mut span = nodes.kind(reference).span();
        let mut parents = nodes.ancestor_kinds(reference);
        if is_module {
            let Some(parent) = parents.by_ref().find(|&p| !is_transparent_wrapper(p)) else {
                return false;
            };
            if !is_exact_exports_member(parent, span) {
                return false;
            }
            span = parent.span();
        }
        let Some(parent) = parents.by_ref().find(|&p| !is_transparent_wrapper(p)) else {
            return false;
        };
        matches!(
            parent,
            AstKind::AssignmentExpression(assign)
                if assign.operator == AssignmentOperator::Assign && assign.left.span() == span
        ) && is_statement_parent(parents)
    }

    pub(in super::super) fn is_deferred_or_loop_read(
        &self,
        symbol: SymbolId,
        name: &IdentifierReference<'_>,
    ) -> bool {
        let Some(ref_id) = name.reference_id.get() else {
            return true;
        };
        let scope = self.bindings.semantic.scoping();
        let nodes = self.bindings.semantic.nodes();
        let decl_span = nodes.kind(scope.symbol_declaration(symbol)).span();
        let node_id = scope.get_reference(ref_id).node_id();
        let ref_span = nodes.kind(node_id).span();
        nodes
            .ancestor_kinds(node_id)
            .take_while(|parent| !parent.span().contains_inclusive(decl_span))
            .any(|parent| {
                matches!(
                    parent,
                    AstKind::Function(_)
                        | AstKind::ArrowFunctionExpression(_)
                        | AstKind::ForStatement(_)
                        | AstKind::ForInStatement(_)
                        | AstKind::ForOfStatement(_)
                        | AstKind::WhileStatement(_)
                        | AstKind::DoWhileStatement(_)
                ) || matches!(
                    parent,
                    AstKind::PropertyDefinition(p)
                        if !p.r#static && p.value.as_ref().is_some_and(|v| v.span().contains_inclusive(ref_span))
                ) || matches!(
                    parent,
                    AstKind::AccessorProperty(p)
                        if !p.r#static && p.value.as_ref().is_some_and(|v| v.span().contains_inclusive(ref_span))
                )
            })
    }
}
