impl<'a> ChunkCalls<'_, 'a> {
    fn remember_mutable_item(&mut self, binding: &oxc_ast::ast::VariableDeclarator<'a>) -> Option<&'a str> {
        let init = binding.init.as_ref()?;
        self.invalidate_references(init, false);
        if self.argument(init) != ChunkValue::PerItem {
            return None;
        }
        let name = binding.id.get_binding_identifier()?.name.as_str();
        if self.guards.shadowed_bindings.contains(name) {
            return None;
        }
        self.values.insert(name, ChunkBinding {
            origin: name,
            aliases: FxHashSet::default(),
            contained: FxHashSet::default(),
            value: ChunkValue::PerItem,
            counter_snapshot: false,
        });
        Some(name)
    }
}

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
                        aliases: FxHashSet::default(),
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

fn mapper_uses_parameter(mapper: &Expression<'_>, spans: &FxHashMap<u32, u32>) -> bool {
    let params = match mapper {
        Expression::ArrowFunctionExpression(function) => &function.params,
        Expression::FunctionExpression(function) => &function.params,
        _ => return false,
    };
    let bindings: FxHashSet<_> = params.items.iter()
        .flat_map(|param| param.pattern.get_binding_identifiers())
        .map(|identifier| {
            let start = identifier.span.start;
            spans.get(&start).copied().unwrap_or(start)
        })
        .collect();
    let mut reads = MapperParameterReads { spans, bindings, found: false };
    match mapper {
        Expression::ArrowFunctionExpression(function) => reads.visit_arrow_function_body(&function.body),
        Expression::FunctionExpression(function) => {
            if let Some(body) = &function.body {
                reads.visit_function_body(body);
            }
        }
        _ => {}
    }
    reads.found
}

struct MapperParameterReads<'a> {
    spans: &'a FxHashMap<u32, u32>,
    bindings: FxHashSet<u32>,
    found: bool,
}

impl<'a> Visit<'a> for MapperParameterReads<'_> {
    fn visit_identifier_reference(&mut self, reference: &IdentifierReference<'a>) {
        self.found |= self.spans.get(&reference.span.start)
            .is_some_and(|binding| self.bindings.contains(binding));
    }

    fn visit_ts_type(&mut self, _: &oxc_ast::ast::TSType<'a>) {}
}
