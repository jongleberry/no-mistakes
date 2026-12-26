//! Member-expression provenance checks for `non_loader_require`.
use super::{is_known_non_loader_value, is_require_key};
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AssignmentTarget, BindingPattern, Class, ClassElement, Expression, MethodDefinitionKind,
    ObjectExpression, ObjectMethodKind, ObjectPropertyKind,
};
use oxc_ast::AstKind;
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{NodeId, Semantic, SymbolId};
use oxc_span::GetSpan;

pub(super) fn is_known_non_loader_member(
    semantic: &Semantic<'_>,
    call_node_id: NodeId,
    object: &Expression<'_>,
) -> bool {
    let scoping = semantic.scoping();
    match unwrap_ts_wrappers(object) {
        Expression::ObjectExpression(obj) => object_require_is_known_non_loader(semantic, obj),
        Expression::NewExpression(new) => class_has_non_loader_require(semantic, &new.callee),
        Expression::ThisExpression(_) => enclosing_class_has_non_loader_require(semantic, call_node_id),
        Expression::Identifier(ident) => {
            let Some(symbol) = scoping.get_reference(ident.reference_id()).symbol_id() else {
                return false;
            };
            if scoping.symbol_is_mutated(symbol) || has_member_assignment(semantic, symbol) {
                return false;
            }
            match semantic.nodes().kind(scoping.symbol_declaration(symbol)) {
                AstKind::Class(class) => class_body_has_non_loader_method(class, true),
                AstKind::VariableDeclarator(decl)
                    if matches!(decl.id, BindingPattern::BindingIdentifier(_)) =>
                {
                    decl.init
                        .as_ref()
                        .map(unwrap_ts_wrappers)
                        .is_some_and(|init| match init {
                            Expression::ObjectExpression(obj) => {
                                object_require_is_known_non_loader(semantic, obj)
                            }
                            Expression::NewExpression(new) => {
                                class_has_non_loader_require(semantic, &new.callee)
                            }
                            _ => false,
                        })
                }
                _ => false,
            }
        }
        _ => false,
    }
}

fn enclosing_class_has_non_loader_require(semantic: &Semantic<'_>, call_node_id: NodeId) -> bool {
    let nodes = semantic.nodes();
    let mut in_static = None;
    for ancestor in nodes.ancestors(call_node_id) {
        match ancestor.kind() {
            AstKind::Function(_) => {
                if !matches!(nodes.parent_kind(ancestor.id()), AstKind::MethodDefinition(_)) {
                    return false;
                }
            }
            AstKind::MethodDefinition(method) if in_static.is_none() => {
                in_static = Some(method.r#static);
            }
            AstKind::Class(class) => {
                return in_static
                    .is_some_and(|want_static| class_body_has_non_loader_method(class, want_static));
            }
            _ => {}
        }
    }
    false
}

fn class_has_non_loader_require(semantic: &Semantic<'_>, callee: &Expression<'_>) -> bool {
    let Expression::Identifier(ident) = unwrap_ts_wrappers(callee) else {
        return false;
    };
    let scoping = semantic.scoping();
    let Some(symbol) = scoping.get_reference(ident.reference_id()).symbol_id() else {
        return false;
    };
    if scoping.symbol_is_mutated(symbol) {
        return false;
    }
    let AstKind::Class(class) = semantic.nodes().kind(scoping.symbol_declaration(symbol)) else {
        return false;
    };
    class_body_has_non_loader_method(class, false)
}

fn class_body_has_non_loader_method(class: &Class<'_>, want_static: bool) -> bool {
    if class.heritage_expression().is_some() {
        return false;
    }
    if !want_static {
        let mut assigns = ThisRequireAssign(false);
        assigns.visit_class_body(&class.body);
        if assigns.0 {
            return false;
        }
    }
    let mut has_method = false;
    for elem in &class.body.body {
        match elem {
            ClassElement::MethodDefinition(m)
                if m.r#static == want_static && !m.key.is_computed() && is_require_key(&m.key) =>
            {
                has_method = m.kind == MethodDefinitionKind::Method;
            }
            ClassElement::PropertyDefinition(p)
                if p.r#static == want_static && !p.key.is_computed() && is_require_key(&p.key) =>
            {
                return false;
            }
            _ => {}
        }
    }
    has_method
}

struct ThisRequireAssign(bool);
impl<'a> Visit<'a> for ThisRequireAssign {
    fn visit_assignment_target(&mut self, target: &AssignmentTarget<'a>) {
        if let AssignmentTarget::StaticMemberExpression(member) = target {
            if matches!(unwrap_ts_wrappers(&member.object), Expression::ThisExpression(_))
                && member.property.name == "require"
            {
                self.0 = true;
            }
        }
        walk::walk_assignment_target(self, target);
    }
}

fn object_require_is_known_non_loader(semantic: &Semantic<'_>, obj: &ObjectExpression<'_>) -> bool {
    let mut known = false;
    for prop in &obj.properties {
        match prop {
            ObjectPropertyKind::SpreadProperty(_) => known = false,
            ObjectPropertyKind::ObjectProperty(property) => {
                if property.key.is_computed() {
                    known = false;
                } else if is_require_key(&property.key) {
                    known = is_known_non_loader_value(semantic, &property.value, &mut Vec::new());
                }
            }
            ObjectPropertyKind::MethodProperty(method) => {
                if method.key.is_computed() {
                    known = false;
                } else if is_require_key(&method.key) {
                    known = method.kind == ObjectMethodKind::Method;
                }
            }
        }
    }
    known
}

fn has_member_assignment(semantic: &Semantic<'_>, symbol: SymbolId) -> bool {
    let nodes = semantic.nodes();
    semantic
        .scoping()
        .get_resolved_references(symbol)
        .any(|reference| writes_through_member(nodes, reference.node_id()))
}

fn writes_through_member(nodes: &oxc_semantic::AstNodes<'_>, mut node: NodeId) -> bool {
    loop {
        let parent = nodes.parent_id(node);
        match nodes.kind(parent) {
            AstKind::StaticMemberExpression(_)
            | AstKind::ComputedMemberExpression(_)
            | AstKind::ParenthesizedExpression(_)
            | AstKind::TSAsExpression(_)
            | AstKind::TSSatisfiesExpression(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::TSTypeAssertion(_) => node = parent,
            AstKind::AssignmentExpression(assign) => {
                return assign.left.span() == nodes.kind(node).span();
            }
            AstKind::UpdateExpression(_)
            | AstKind::ForInStatement(_)
            | AstKind::ForOfStatement(_) => return true,
            _ => return false,
        }
    }
}
