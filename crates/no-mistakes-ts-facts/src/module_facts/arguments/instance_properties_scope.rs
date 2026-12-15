use oxc_ast::{
    ast::{BindingPattern, Statement, VariableDeclarationKind, VariableDeclarator},
    AstKind,
};
use oxc_semantic::Semantic;
use oxc_span::GetSpan;
use oxc_syntax::node::NodeId;

pub(super) fn is_member_invocation(semantic: &Semantic<'_>, member_id: NodeId) -> bool {
    let mut span = semantic.nodes().kind(member_id).span();
    let Some(parent) = semantic.nodes().ancestors(member_id).find(|a| {
        let transparent = matches!(
            a.kind(),
            AstKind::ParenthesizedExpression(_)
                | AstKind::TSAsExpression(_)
                | AstKind::TSSatisfiesExpression(_)
                | AstKind::TSNonNullExpression(_)
                | AstKind::ChainExpression(_)
        );
        if transparent {
            span = a.kind().span();
        }
        !transparent
    }) else {
        return false;
    };
    match parent.kind() {
        AstKind::CallExpression(call) => call.callee.span() == span,
        AstKind::NewExpression(call) => call.callee.span() == span,
        AstKind::TaggedTemplateExpression(tpl) => tpl.tag.span() == span,
        _ => false,
    }
}

pub(super) fn nearest_function(semantic: &Semantic<'_>, node: NodeId) -> Option<NodeId> {
    semantic.nodes().ancestors(node).find_map(|ancestor| {
        matches!(
            ancestor.kind(),
            AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)
        )
        .then_some(ancestor.id())
    })
}

pub(super) fn has_unordered_use(semantic: &Semantic<'_>, node: NodeId, decl: NodeId) -> bool {
    let nodes = semantic.nodes();
    let per_iteration = matches!(
        nodes.parent_kind(decl),
        AstKind::VariableDeclaration(declaration)
            if matches!(declaration.kind, VariableDeclarationKind::Let | VariableDeclarationKind::Const)
    );
    let decl_span = nodes.kind(decl).span();
    nearest_function(semantic, node) != nearest_function(semantic, decl)
        || nodes
            .ancestors(node)
            .map(|ancestor| ancestor.kind())
            .take_while(|kind| {
                !matches!(
                    kind,
                    AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)
                )
            })
            .filter_map(loop_body)
            .any(|body| !per_iteration || !body.span().contains_inclusive(decl_span))
}

fn loop_body<'a>(kind: AstKind<'a>) -> Option<&'a Statement<'a>> {
    match kind {
        AstKind::ForStatement(loop_) => Some(&loop_.body),
        AstKind::ForInStatement(loop_) => Some(&loop_.body),
        AstKind::ForOfStatement(loop_) => Some(&loop_.body),
        AstKind::WhileStatement(loop_) => Some(&loop_.body),
        AstKind::DoWhileStatement(loop_) => Some(&loop_.body),
        _ => None,
    }
}

pub(super) fn is_unconditional_assign_initializer(
    semantic: &Semantic<'_>,
    call: NodeId,
    decl_block: Option<NodeId>,
) -> bool {
    let (span, declarator) = super::ast::non_transparent_parent(semantic, call);
    matches!(semantic.nodes().kind(declarator), AstKind::VariableDeclarator(decl)
        if decl.init.as_ref().is_some_and(|init| init.span() == span))
        && decl_block.is_some_and(|block| {
            semantic
                .nodes()
                .ancestors(declarator)
                .nth(1)
                .is_some_and(|node| node.id() == block)
        })
}

pub(super) fn stable_const_alias(
    semantic: &Semantic<'_>,
    decl: &VariableDeclarator<'_>,
    decl_id: NodeId,
) -> bool {
    let AstKind::VariableDeclaration(parent) = semantic.nodes().parent_kind(decl_id) else {
        return false;
    };
    let BindingPattern::BindingIdentifier(binding) = &decl.id else {
        return false;
    };
    parent.kind == VariableDeclarationKind::Const
        && binding.symbol_id.get().is_some_and(|symbol| {
            !semantic
                .scoping()
                .get_resolved_references(symbol)
                .any(|reference| reference.flags().is_write())
        })
}

pub(super) fn in_exception_handler(semantic: &Semantic<'_>, node: NodeId) -> bool {
    let span = semantic.nodes().kind(node).span();
    semantic.nodes().ancestors(node).any(|ancestor| {
        let AstKind::TryStatement(statement) = ancestor.kind() else {
            return false;
        };
        statement
            .handler
            .as_ref()
            .is_some_and(|handler| handler.span.contains_inclusive(span))
            || statement
                .finalizer
                .as_ref()
                .is_some_and(|block| block.span.contains_inclusive(span))
    })
}
