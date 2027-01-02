pub(super) fn collect<'s, 'a>(
    value: &'s CallExpression<'a>,
    id: oxc_semantic::NodeId,
    semantic: &Semantic<'_>,
    loaders: &mut super::super::node_loaders::Collector<'s, 'a>,
    facts: &mut TypeScriptModuleFacts,
) {
    let before = facts.loads.len() + facts.created_requires.len();
    require(value, semantic, loaders, facts);
    if facts.loads.len() + facts.created_requires.len() == before {
        return;
    }
    if super::selectors::discarded::unused(id, semantic) {
        facts.discarded_loads.insert(value.span.start);
    }
    let mut calls = Vec::new();
    if let Some(names) = super::selectors::awaited(id, semantic, &mut calls) {
        if !value.optional
            && !calls.is_empty()
            && facts.loads.last().is_some_and(|load| {
                load.span.start == value.span.start
                    && matches!(load.specifier.as_str(), "fs" | "node:fs")
            })
        {
            if let Some(sites) = direct_calls(id, semantic) {
                facts.direct_require_calls.insert(value.span.start, sites);
            }
        }
        facts
            .require_selectors
            .insert(value.span.start, (names, calls));
    }
}

/// The selector summary deduplicates member names. A separate list preserves
/// every call offset so a resolved call cannot stand in for an escaped alias.
fn direct_calls(id: oxc_semantic::NodeId, semantic: &Semantic<'_>) -> Option<Vec<(u32, String)>> {
    use oxc_ast::ast::{BindingPattern, VariableDeclarationKind};
    use oxc_span::GetSpan;

    let nodes = semantic.nodes();
    let declaration = nodes.parent_id(id);
    let AstKind::VariableDeclarator(variable) = nodes.kind(declaration) else {
        return None;
    };
    let BindingPattern::BindingIdentifier(binding) = &variable.id else {
        return None;
    };
    if !matches!(
        nodes.parent_kind(nodes.parent_id(declaration)),
        AstKind::Program(_)
    ) || !matches!(nodes.parent_kind(declaration), AstKind::VariableDeclaration(d)
        if d.kind == VariableDeclarationKind::Const)
    {
        return None;
    }
    semantic
        .scoping()
        .get_resolved_references(binding.symbol_id.get()?)
        .map(|reference| {
            let member_id = nodes.parent_id(reference.node_id());
            let AstKind::StaticMemberExpression(member) = nodes.kind(member_id) else {
                return None;
            };
            let AstKind::CallExpression(call) = nodes.parent_kind(member_id) else {
                return None;
            };
            (!member.optional && !call.optional && call.callee.span() == member.span)
                .then(|| (call.span.start, member.property.name.to_string()))
        })
        .collect()
}
