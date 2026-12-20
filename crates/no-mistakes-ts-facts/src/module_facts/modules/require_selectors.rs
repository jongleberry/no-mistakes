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
    if let Some(names) = super::selectors::awaited(id, semantic, &mut Vec::new()) {
        facts.require_selectors.insert(value.span.start, names);
    }
}
