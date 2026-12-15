// Callable IDs describe dispatch. Even anonymous functions without a dispatch
// identity have distinct execution times, so use syntax spans for this proof.
#[derive(Default)]
struct ChunkSources {
    settings: ChunkSettings,
    body: Option<u32>,
    owners: FxHashMap<u32, Option<u32>>,
    writes: Vec<(u32, Option<u32>)>,
    inputs: FxHashSet<u32>,
    captured_writes: FxHashSet<u32>,
}

impl ChunkSources {
    fn collect(&mut self, program: &Program<'_>, spans: &FxHashMap<u32, u32>) {
        self.visit_program(program);
        for (offset, owner) in self.writes.drain(..) {
            let binding = binding_offset(spans, offset);
            self.inputs.remove(&binding);
            if self.owners.get(&binding).is_some_and(|decl| *decl != owner) {
                self.captured_writes.insert(binding);
            }
        }
    }
}

impl<'a> Visit<'a> for ChunkSources {
    fn visit_formal_parameters(&mut self, params: &oxc_ast::ast::FormalParameters<'a>) {
        for param in &params.items {
            if let Some(id) = param.pattern.get_binding_identifier() {
                self.inputs.insert(id.span.start);
            }
        }
        walk::walk_formal_parameters(self, params);
    }

    fn visit_function(&mut self, function: &Function<'a>, flags: oxc_syntax::scope::ScopeFlags) {
        let outer = self.body.replace(function.span.start);
        walk::walk_function(self, function, flags);
        self.body = outer;
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        let outer = self.body.replace(arrow.span.start);
        walk::walk_arrow_function_expression(self, arrow);
        self.body = outer;
    }

    fn visit_variable_declaration(&mut self, declaration: &VariableDeclaration<'a>) {
        match declaration.kind {
            VariableDeclarationKind::Let => {
                for item in &declaration.declarations {
                    if let Some(id) = item.id.get_binding_identifier() {
                        self.owners.insert(id.span.start, self.body);
                    }
                }
            }
            VariableDeclarationKind::Var => {
                // An initialized var can overwrite a parameter in the same binding.
                for item in declaration.declarations.iter().filter(|item| item.init.is_some()) {
                    for id in item.id.get_binding_identifiers() {
                        self.writes.push((id.span.start, self.body));
                    }
                }
            }
            _ => {}
        }
        walk::walk_variable_declaration(self, declaration);
    }

    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        self.owners.insert(id.span.start, self.body);
    }

    fn visit_assignment_target(&mut self, target: &AssignmentTarget<'a>) {
        if matches!(target, AssignmentTarget::ComputedMemberExpression(member)
            if matches!(member.object.get_inner_expression(), Expression::Identifier(_))
                && extract_value_flow::write_targets::static_key(&member.expression)
                    .is_some_and(|key| array_index_property(&key)))
        {
            walk::walk_assignment_target(self, target);
            return;
        }
        if let Some((root, _)) = chunk_assignment_root(target) {
            self.writes.push((root.span.start, self.body));
        } else {
            extract_value_flow::root_targets::for_each_root(target, |_, offset| {
                self.writes.push((offset, self.body));
            });
        }
        walk::walk_assignment_target(self, target);
    }
}
