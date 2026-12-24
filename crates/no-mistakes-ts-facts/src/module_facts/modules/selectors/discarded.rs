use super::{parent, AstKind, BindingPattern, NodeId, Semantic};

pub(in super::super) fn unused(node: NodeId, semantic: &Semantic<'_>) -> bool {
    let mut current = node;
    loop {
        let Some((id, kind)) = parent(current, semantic) else {
            return false;
        };
        match kind {
            AstKind::AwaitExpression(_) => current = id,
            AstKind::ExpressionStatement(_) => return true,
            AstKind::UnaryExpression(value) => {
                return value.operator == oxc_syntax::operator::UnaryOperator::Void;
            }
            AstKind::VariableDeclarator(value) => {
                let BindingPattern::BindingIdentifier(binding) = &value.id else {
                    return false;
                };
                let Some(symbol) = binding.symbol_id.get() else {
                    return false;
                };
                return !exported(id, semantic)
                    && !semantic
                        .scoping()
                        .get_resolved_references(symbol)
                        .any(|reference| {
                            let flags = reference.flags();
                            flags.is_value()
                                && !flags.is_value_as_type()
                                && !matches!(parent(reference.node_id(), semantic),
                                    Some((_, AstKind::UnaryExpression(value)))
                                    if value.operator == oxc_syntax::operator::UnaryOperator::Void)
                        });
            }
            _ => return false,
        }
    }
}

/// Names that `const { Name } = await import("x")` binds and never refers to.
pub(super) fn unread_names(import: NodeId, semantic: &Semantic<'_>) -> Vec<String> {
    let declared = parent(import, semantic).and_then(|(id, _)| parent(id, semantic));
    let Some((id, AstKind::VariableDeclarator(declarator))) = declared else {
        return Vec::new();
    };
    let BindingPattern::ObjectPattern(object) = &declarator.id else {
        return Vec::new();
    };
    if exported(id, semantic) {
        return Vec::new();
    }
    let mut names = std::collections::BTreeMap::new();
    for property in &object.properties {
        let unread = match &property.value {
            BindingPattern::BindingIdentifier(binding) => binding
                .symbol_id
                .get()
                .is_some_and(|symbol| semantic.scoping().symbol_is_unused(symbol)),
            _ => false,
        };
        if let Some(name) = crate::ast::property_key_name(&property.key) {
            *names.entry(name.into_owned()).or_insert(true) &= unread;
        }
    }
    let unread = names.into_iter().filter(|(_, unread)| *unread);
    unread.map(|(name, _)| name).collect()
}

fn exported(declarator: NodeId, semantic: &Semantic<'_>) -> bool {
    semantic.nodes().ancestors(declarator).take(2).any(|node| {
        matches!(
            node.kind(),
            AstKind::ExportNamedDeclaration(_) | AstKind::ExportDeclaration(_)
        )
    })
}
