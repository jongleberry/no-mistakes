fn collect_binding_refs<'a>(node: ModuleBindingNode<'a>, names: &mut FxHashSet<&'a str>) {
    collect_refs_with(names, |v| match node {
        ModuleBindingNode::Function(f) => v.visit_function(f, oxc_syntax::scope::ScopeFlags::empty()),
        ModuleBindingNode::Class(c) => v.visit_class(c),
        ModuleBindingNode::Declarator(d) => v.visit_variable_declarator(d),
        ModuleBindingNode::Expression(e) => v.visit_expression(e),
    });
}

struct RefCollector<'a, 'b> {
    saw_this: bool,
    names: &'b mut FxHashSet<&'a str>,
}

impl<'a> Visit<'a> for RefCollector<'a, '_> {
    fn visit_this_expression(&mut self, _: &oxc_ast::ast::ThisExpression) {
        self.saw_this = true;
    }
    fn visit_identifier_reference(&mut self, reference: &IdentifierReference<'a>) {
        self.names.insert(reference.name.as_str());
    }
    fn visit_ts_type(&mut self, _: &oxc_ast::ast::TSType<'a>) {}
}

fn collect_refs_with<'a>(
    names: &mut FxHashSet<&'a str>,
    visit: impl FnOnce(&mut RefCollector<'a, '_>),
) -> bool {
    let mut refs = RefCollector { names, saw_this: false };
    visit(&mut refs);
    refs.saw_this
}
