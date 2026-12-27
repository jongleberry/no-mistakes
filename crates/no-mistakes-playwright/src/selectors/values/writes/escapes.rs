use oxc_ast::AstKind;
use oxc_semantic::Semantic;
use oxc_span::GetSpan;
use oxc_syntax::node::NodeId;

/// A map may be changed through another binding or through a method's
/// receiver. Export specifiers only name bindings, and importer-side writes
/// are assessed in that file.
pub(super) fn object(semantic: &Semantic<'_>, mut node: NodeId) -> bool {
    let nodes = semantic.nodes();
    let mut member = false;
    loop {
        let span = nodes.kind(node).span();
        match nodes.parent_kind(node) {
            AstKind::TSAsExpression(_)
            | AstKind::TSSatisfiesExpression(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::TSTypeAssertion(_)
            | AstKind::ParenthesizedExpression(_) => {}
            AstKind::StaticMemberExpression(access) if access.object.span() == span => {
                member = true;
            }
            AstKind::ComputedMemberExpression(access) if access.object.span() == span => {
                member = true;
            }
            // Object spread copies properties without exposing the original.
            AstKind::SpreadElement(_)
                if matches!(
                    nodes.parent_kind(nodes.parent_id(node)),
                    AstKind::ObjectExpression(_)
                ) =>
            {
                return false
            }
            AstKind::ExportSpecifier(_) | AstKind::ExportDefaultDeclaration(_) => return false,
            // Destructuring copies the selected values and creates a fresh
            // rest object. It never aliases the map itself.
            AstKind::VariableDeclarator(declaration)
                if matches!(
                    declaration.id,
                    oxc_ast::ast::BindingPattern::ObjectPattern(_)
                ) =>
            {
                return false;
            }
            AstKind::CallExpression(call) if member => return call.callee.span() == span,
            AstKind::TaggedTemplateExpression(tag) if member => return tag.tag.span() == span,
            _ => return !member,
        }
        node = nodes.parent_id(node);
    }
}
