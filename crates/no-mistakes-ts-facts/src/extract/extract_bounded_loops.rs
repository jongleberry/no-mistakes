impl ImportCollector {
    fn record_chunk_calls(&mut self, statement: &oxc_ast::ast::ForStatement<'_>) {
        if !self.collect_query_chunk_proofs || self.inside_per_item(statement.span) {
            return;
        }
        let Some((counter, array, step)) = chunk_loop(self, statement) else {
            return;
        };
        let mut guards = CursorGuards {
            chunk_source: Some((self, array)),
            ..CursorGuards::default()
        };
        guards.visit_statement(&statement.body);
        let written_roots: FxHashSet<_> = guards
            .writes
            .keys()
            .filter_map(|key| key.split('.').next())
            .collect();
        if guards.opaque
            || !self.chunk_tags_trusted(&statement.body, &guards, &written_roots)
            || guards.writes.contains_key(counter)
            || guards.bindings.contains(counter)
            || self.slice_source_written(&guards, array)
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
        let calls = ChunkCalls {
            collector: self,
            written_roots,
            counter,
            array,
            step,
            body_start: statement.body.span().start,
            values: FxHashMap::default(),
            mutable_items: FxHashMap::default(),
            carried_items: FxHashMap::default(),
            carry_edges: FxHashMap::default(),
            shared_item_write: false,
            item_objects: FxHashSet::default(),
            invalidated: FxHashSet::default(),
            offsets: Vec::new(),
        };
        for offset in calls.batch_offsets(&statement.body) {
            self.record_bounded_batch_call(offset);
        }
    }

    fn chunk_tags_trusted(
        &self,
        body: &Statement<'_>,
        guards: &CursorGuards<'_>,
        written_roots: &FxHashSet<&str>,
    ) -> bool {
        if guards.chunk_tags.is_empty() {
            return true;
        }
        let trusted_outer = |name: &str| {
            !guards.bindings.contains(name)
                && !written_roots.contains(name)
                && self.bounded_sql_tag_binding(name, self.callee_binding_scope(name))
        };
        let mut aliases = FxHashSet::default();
        if let Statement::BlockStatement(block) = body {
            for statement in &block.body {
                let Statement::VariableDeclaration(declaration) = statement else {
                    continue;
                };
                if declaration.kind != VariableDeclarationKind::Const {
                    continue;
                }
                for binding in &declaration.declarations {
                    let Some(name) = binding_identifier_name(&binding.id) else {
                        continue;
                    };
                    let Some(Expression::Identifier(source)) =
                        binding.init.as_ref().map(Expression::get_inner_expression)
                    else {
                        continue;
                    };
                    if !guards.shadowed_bindings.contains(name)
                        && !written_roots.contains(name)
                        && (aliases.contains(source.name.as_str()) || trusted_outer(source.name.as_str()))
                    {
                        aliases.insert(name);
                    }
                }
            }
        }
        guards.chunk_tags.iter().all(|name| aliases.contains(name.as_str()) || trusted_outer(name))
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

fn array_index_property(property: &str) -> bool {
    !property.starts_with('+')
        && !(property.starts_with('0') && property.len() > 1)
        && property.parse::<u32>().is_ok_and(|index| index != u32::MAX)
}

fn chunk_loop<'a>(
    collector: &ImportCollector,
    statement: &'a oxc_ast::ast::ForStatement<'a>,
) -> Option<(&'a str, &'a str, ChunkStep<'a>)> {
    let (counter, array, increment) = chunk_header(statement)?;
    if !collector.bounded_array(array) {
        return None;
    }
    let exact = collector.bounded_number(increment);
    let value = exact.or_else(|| collector.clamp_cap(increment, false))?;
    let step = ChunkStep { value, exact: exact.is_some(), expr: increment };
    (value > 1.0 && value.fract() == 0.0).then_some((counter, array, step))
}

fn chunk_header<'a>(
    statement: &'a oxc_ast::ast::ForStatement<'a>,
) -> Option<(&'a str, &'a str, &'a Expression<'a>)> {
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
    let Expression::AssignmentExpression(update) = statement.update.as_ref()? else {
        return None;
    };
    if update.operator != oxc_ast::ast::AssignmentOperator::Addition
        || !matches!(&update.left, AssignmentTarget::AssignmentTargetIdentifier(id) if id.name == counter)
    {
        return None;
    }
    Some((counter, array.name.as_str(), &update.right))
}

// A method name such as includes on an unrelated options object does not
// establish that the method is an array read.
fn chunk_source_read(
    collector: &ImportCollector,
    source: &str,
    member: &oxc_ast::ast::MemberExpression<'_>,
) -> bool {
    let Expression::Identifier(receiver) = member.object().get_inner_expression() else {
        return false;
    };
    matches!(
        member.static_property_name().and_then(|name| name.as_str()),
        Some("slice" | "includes" | "join" | "indexOf" | "lastIndexOf" | "at")
    ) && collector.same_chunk_source(source, receiver.name.as_str())
}
