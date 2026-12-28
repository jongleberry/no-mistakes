use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic};
use oxc_span::GetSpan;

pub(super) fn call_reference(semantic: &Semantic<'_>, id: NodeId) -> bool {
    let nodes = semantic.nodes();
    let mut span = nodes.get_node(id).span();
    let mut member = false;
    for parent in nodes.ancestors(id) {
        match parent.kind() {
            AstKind::CallExpression(call) => return call.callee.span() == span,
            AstKind::StaticMemberExpression(member_expression)
                if !member && member_expression.object.span() == span =>
            {
                member = true;
                span = member_expression.span();
            }
            AstKind::NewExpression(expr) if expr.callee.span() == span => span = expr.span,
            AstKind::ParenthesizedExpression(_)
            | AstKind::TSAsExpression(_)
            | AstKind::TSSatisfiesExpression(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::ChainExpression(_) => span = parent.span(),
            _ => return false,
        }
    }
    false
}

// A loader that escapes into another value can be invoked there. Only direct
// discarded, type, and re-export reads are proof that this reference cannot call it.
pub(super) fn escape_reference(semantic: &Semantic<'_>, id: NodeId, namespace: bool) -> bool {
    let nodes = semantic.nodes();
    let mut span = nodes.get_node(id).span();
    for parent in nodes.ancestors(id) {
        match parent.kind() {
            AstKind::ParenthesizedExpression(_)
            | AstKind::TSAsExpression(_)
            | AstKind::TSSatisfiesExpression(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::AwaitExpression(_)
            | AstKind::ChainExpression(_) => span = parent.span(),
            AstKind::StaticMemberExpression(member)
                if namespace && member.object.span() == span =>
            {
                span = member.span();
            }
            AstKind::CallExpression(call) if call.callee.span() == span => return false,
            AstKind::UnaryExpression(_)
            | AstKind::ExpressionStatement(_)
            | AstKind::ExportSpecifier(_)
            | AstKind::ExportDefaultDeclaration(_)
            | AstKind::TSTypeQuery(_) => return false,
            _ => return true,
        }
    }
    false
}

// A direct export with no local readers can only be invoked by importers.
pub(super) fn isolated_export(semantic: &Semantic<'_>, id: NodeId) -> Option<String> {
    let mut parents = semantic.nodes().ancestors(id);
    let arrow = parents.find(|p| {
        matches!(
            p.kind(),
            AstKind::ArrowFunctionExpression(_) | AstKind::Function(_)
        )
    })?;
    let AstKind::VariableDeclarator(v) = parents.next()?.kind() else {
        return None;
    };
    if !matches!(arrow.kind(), AstKind::ArrowFunctionExpression(_))
        || v.init.as_ref()?.span() != arrow.span()
        || !matches!(parents.nth(1)?.kind(), AstKind::ExportDeclaration(_))
    {
        return None;
    }
    let binding = v.id.get_binding_identifier()?;
    let mut readers = semantic
        .scoping()
        .get_resolved_references(binding.symbol_id.get()?);
    readers.next().is_none().then(|| binding.name.to_string())
}

// Only follow the receiver spine. A parenthesized expression ends the chain.
pub(super) fn optional_receiver(mut expr: &oxc_ast::ast::Expression<'_>) -> bool {
    use oxc_ast::ast::Expression;
    loop {
        match expr {
            Expression::CallExpression(call) if call.optional => return true,
            Expression::CallExpression(call) => expr = &call.callee,
            Expression::TSNonNullExpression(non_null) => expr = &non_null.expression,
            _ => {
                let Some(member) = expr.as_member_expression() else {
                    return false;
                };
                if member.optional() {
                    return true;
                }
                expr = member.object();
            }
        }
    }
}
