impl<'a> ChunkCalls<'_, 'a> {
    fn remember_chunk_destructuring(
        &mut self,
        declaration: &oxc_ast::ast::VariableDeclarator<'a>,
        declared: &mut Vec<&'a str>,
    ) {
        let Some(init) = &declaration.init else {
            return;
        };
        if self.argument(init) == ChunkValue::Independent {
            return;
        }
        let mut contained = FxHashSet::default();
        self.retained_origins(init, false, &mut contained);
        for identifier in declaration.id.get_binding_identifiers() {
            let name = identifier.name.as_str();
            if !self.guards.shadowed_bindings.contains(name) {
                self.values.insert(
                    name,
                    ChunkBinding {
                        origin: name,
                        contained: contained.clone(),
                        value: ChunkValue::PerItem,
                        counter_snapshot: false,
                    },
                );
                declared.push(name);
            }
        }
    }
}

fn mapper_uses_parameter(mapper: &Expression<'_>, parameters: &FxHashSet<&str>) -> bool {
    if parameters.is_empty() {
        return false;
    }
    #[derive(Default)]
    struct BodyNames<'a> {
        references: FxHashSet<&'a str>,
        bindings: FxHashSet<&'a str>,
    }

    impl<'a> Visit<'a> for BodyNames<'a> {
        fn visit_binding_identifier(&mut self, identifier: &oxc_ast::ast::BindingIdentifier<'a>) {
            self.bindings.insert(identifier.name.as_str());
        }

        fn visit_identifier_reference(&mut self, identifier: &IdentifierReference<'a>) {
            self.references.insert(identifier.name.as_str());
        }

        fn visit_ts_type(&mut self, _: &oxc_ast::ast::TSType<'a>) {}
    }

    // A same-name body binding makes the reference ambiguous for this proof.
    let mut names = BodyNames::default();
    match mapper {
        Expression::ArrowFunctionExpression(function) => {
            names.visit_arrow_function_body(&function.body);
        }
        Expression::FunctionExpression(function) => {
            if let Some(body) = &function.body {
                names.visit_function_body(body);
            }
        }
        _ => return false,
    }
    parameters
        .iter()
        .any(|name| names.references.contains(name) && !names.bindings.contains(name))
}
