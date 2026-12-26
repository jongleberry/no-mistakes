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
