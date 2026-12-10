impl ImportCollector {
    fn record_chunk_calls(&mut self, statement: &oxc_ast::ast::ForStatement<'_>) {
        if !self.collect_per_item_calls || self.inside_per_item(statement.span) {
            return;
        }
        let Some((counter, array, step)) = chunk_loop(self, statement) else {
            return;
        };
        let mut guards = CursorGuards {
            chunk_arguments: true,
            ..CursorGuards::default()
        };
        guards.visit_statement(&statement.body);
        let written_roots: FxHashSet<_> = guards
            .writes
            .keys()
            .filter_map(|key| key.split('.').next())
            .collect();
        if guards.opaque
            || guards.chunk_tags.iter().any(|name| {
                guards.bindings.contains(name)
                    || written_roots.contains(name.as_str())
                    || !self.default_sql_tag_binding(name, self.callee_binding_scope(name))
            })
            || guards.writes.contains_key(counter)
            || guards.bindings.contains(counter)
            || written_roots.contains(array)
            || guards.bindings.contains(array)
            || self
                .chunk_step_member_roots(step)
                .iter()
                .any(|root| guards.escaped.contains(root))
            || self.chunk_step_roots(step).iter().any(|root| {
                guards.bindings.contains(root)
                    || written_roots.contains(root.as_str())
            })
        {
            return;
        }
        let mut calls = ChunkCalls {
            collector: self,
            guards: &guards,
            written_roots,
            counter,
            array,
            step,
            values: FxHashMap::default(),
            invalidated: FxHashSet::default(),
            offsets: Vec::new(),
        };
        calls.visit_statement(&statement.body);
        let offsets = calls.offsets;
        for offset in offsets {
            self.record_bounded_batch_call(offset);
        }
    }

    fn inside_per_item(&self, span: oxc_span::Span) -> bool {
        self.per_item_ranges
            .get(&self.current_function_id())
            .into_iter()
            .flatten()
            .any(|range| {
                range.span.start <= span.start
                    && span.end <= range.span.end
                    && range
                        .guard
                        .as_ref()
                        .is_none_or(|guard| !self.bounded_domains.guard_valid(guard))
            })
    }
}

fn chunk_loop<'a>(
    collector: &ImportCollector,
    statement: &'a oxc_ast::ast::ForStatement<'a>,
) -> Option<(&'a str, &'a str, ChunkStep<'a>)> {
    let oxc_ast::ast::ForStatementInit::VariableDeclaration(init) = statement.init.as_ref()? else {
        return None;
    };
    if init.kind != VariableDeclarationKind::Let || init.declarations.len() != 1 {
        return None;
    }
    let declaration = &init.declarations[0];
    if !matches!(&declaration.init, Some(Expression::NumericLiteral(value)) if value.value == 0.0) {
        return None;
    }
    let counter = binding_identifier_name(&declaration.id)?;
    let Expression::BinaryExpression(test) = statement.test.as_ref()? else {
        return None;
    };
    if test.operator != BinaryOperator::LessThan
        || !matches!(&test.left, Expression::Identifier(id) if id.name == counter)
    {
        return None;
    }
    let Expression::StaticMemberExpression(length) = &test.right else {
        return None;
    };
    if length.property.name != "length" {
        return None;
    }
    let Expression::Identifier(array) = &length.object else {
        return None;
    };
    if !matches!(collector.bounded_value(array.name.as_str()),
        Some(BoundedValue::Array | BoundedValue::Tuple | BoundedValue::Sequence))
    {
        return None;
    }
    let Expression::AssignmentExpression(update) = statement.update.as_ref()? else {
        return None;
    };
    if update.operator != oxc_ast::ast::AssignmentOperator::Addition
        || !matches!(&update.left, AssignmentTarget::AssignmentTargetIdentifier(id) if id.name == counter)
    {
        return None;
    }
    let exact = collector.bounded_number(&update.right);
    let value = exact.or_else(|| collector.clamp_cap(&update.right, false))?;
    let step = ChunkStep {
        value,
        exact: exact.is_some(),
        expr: &update.right,
    };
    (value > 1.0 && value.fract() == 0.0).then_some((counter, array.name.as_str(), step))
}
