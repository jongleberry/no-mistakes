//! Identifies `require` call targets statically proven not to be module loaders.
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    BindingPattern, Expression, ObjectExpression, ObjectMethodKind, ObjectPropertyKind, Program,
    PropertyKey,
};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic, SemanticBuilder, SymbolId};
use oxc_span::GetSpan;

pub(super) fn collect(program: &Program<'_>) -> Vec<u32> {
    let built = SemanticBuilder::new().with_build_nodes(true).build(program);
    let semantic = &built.semantic;
    let scoping = semantic.scoping();
    let nodes = semantic.nodes();
    let mut offsets = Vec::new();
    for node in nodes.iter() {
        let AstKind::CallExpression(call) = node.kind() else {
            continue;
        };
        match unwrap_ts_wrappers(&call.callee) {
            Expression::Identifier(ident) if ident.name == "require" => {
                let Some(symbol) = scoping.get_reference(ident.reference_id()).symbol_id() else {
                    continue;
                };
                if is_known_non_loader_binding(semantic, symbol) {
                    offsets.push(ident.span.start);
                }
            }
            Expression::StaticMemberExpression(member) if member.property.name == "require" => {
                if is_known_non_loader_member(semantic, &member.object) {
                    offsets.push(member.property.span.start);
                }
            }
            _ => {}
        }
    }
    offsets.sort_unstable();
    offsets.dedup();
    offsets
}

fn is_known_non_loader_binding(semantic: &Semantic<'_>, symbol: SymbolId) -> bool {
    let scoping = semantic.scoping();
    if scoping.symbol_is_mutated(symbol) {
        return false;
    }
    match semantic.nodes().kind(scoping.symbol_declaration(symbol)) {
        AstKind::Function(_) | AstKind::Class(_) => true,
        AstKind::FormalParameter(param) => param
            .initializer
            .as_ref()
            .is_none_or(|expr| is_known_non_loader_value(expr)),
        AstKind::VariableDeclarator(decl)
            if matches!(decl.id, BindingPattern::BindingIdentifier(_)) =>
        {
            decl.init
                .as_ref()
                .is_some_and(|expr| is_known_non_loader_value(expr))
        }
        _ => false,
    }
}

fn is_known_non_loader_member(semantic: &Semantic<'_>, object: &Expression<'_>) -> bool {
    let scoping = semantic.scoping();
    match unwrap_ts_wrappers(object) {
        Expression::ObjectExpression(obj) => object_require_is_known_non_loader(obj),
        Expression::Identifier(ident) => {
            let Some(symbol) = scoping.get_reference(ident.reference_id()).symbol_id() else {
                return false;
            };
            if scoping.symbol_is_mutated(symbol) || has_member_assignment(semantic, symbol) {
                return false;
            }
            let AstKind::VariableDeclarator(decl) =
                semantic.nodes().kind(scoping.symbol_declaration(symbol))
            else {
                return false;
            };
            if !matches!(decl.id, BindingPattern::BindingIdentifier(_)) {
                return false;
            }
            decl.init
                .as_ref()
                .map(unwrap_ts_wrappers)
                .is_some_and(|init| {
                    matches!(
                        init,
                        Expression::ObjectExpression(obj) if object_require_is_known_non_loader(obj)
                    )
                })
        }
        _ => false,
    }
}

fn is_known_non_loader_value(expr: &Expression<'_>) -> bool {
    matches!(
        unwrap_ts_wrappers(expr),
        Expression::ArrowFunctionExpression(_)
            | Expression::FunctionExpression(_)
            | Expression::ObjectExpression(_)
            | Expression::ArrayExpression(_)
            | Expression::ClassExpression(_)
            | Expression::StringLiteral(_)
            | Expression::NumericLiteral(_)
            | Expression::BooleanLiteral(_)
            | Expression::NullLiteral(_)
            | Expression::TemplateLiteral(_)
    )
}

fn is_require_key(key: &PropertyKey<'_>) -> bool {
    matches!(key, PropertyKey::StaticIdentifier(id) if id.name == "require")
        || matches!(key, PropertyKey::StringLiteral(lit) if lit.value == "require")
}

fn object_require_is_known_non_loader(obj: &ObjectExpression<'_>) -> bool {
    let mut known = false;
    for prop in &obj.properties {
        match prop {
            ObjectPropertyKind::SpreadProperty(_) => known = false,
            ObjectPropertyKind::ObjectProperty(property) => {
                if property.key.is_computed() {
                    known = false;
                } else if is_require_key(&property.key) {
                    known = is_known_non_loader_value(&property.value);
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
