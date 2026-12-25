fn visit_await_expression_with_capture(
    collector: &mut ImportCollector,
    expression: &oxc_ast::ast::AwaitExpression<'_>,
) {
    let unconditional = collector.is_unconditional_top_level(expression.span.start);
    if collector.collect_value_flow && unconditional {
        if let Expression::ImportExpression(import) =
            crate::syntax_helpers::unwrap_ts_wrappers(&expression.argument)
        {
            if let Some(specifier) = static_import_specifier(&import.source) {
                collector.value_flow.callbacks.top_level_runtime_loads.push((
                    specifier,
                    ImportKind::Dynamic,
                    expression.span.end,
                ));
            }
        }
    }
    collector.invalidate_replacement_expression();
    collector.record_unknown_fresh_call(expression.span.end);
    collector.record_await_end(expression.span.end);
    collector.note_held_client_await(expression);
    walk::walk_await_expression(collector, expression);
    collector.note_top_level_await(expression.span.end, unconditional);
    // Operand evaluation can create the first capture; completion must
    // invalidate it even when the pre-operand path was still cold.
    collector.record_descriptor_call(expression.span.end);
}

fn visit_yield_expression_with_capture(
    collector: &mut ImportCollector,
    expression: &oxc_ast::ast::YieldExpression<'_>,
) {
    collector.invalidate_replacement_expression();
    collector.record_unknown_fresh_call(expression.span.end);
    walk::walk_yield_expression(collector, expression);
    collector.record_descriptor_call(expression.span.end);
}

fn visit_unary_expression_with_delete(
    collector: &mut ImportCollector,
    expression: &oxc_ast::ast::UnaryExpression<'_>,
) {
    let previous = collector.metadata_rows.writing;
    if expression.operator == oxc_syntax::operator::UnaryOperator::Delete {
        collector.metadata_rows.writing = true;
        collector.invalidate_replacement_expression();
        if collector.collect_value_flow {
            if let Some((name, path, start)) =
                extract_value_flow::write_targets::from_expression(&expression.argument)
            {
                collector.record_reassigned_callable_alias_path(
                    &name,
                    start,
                    Some(&path),
                    expression.span.end,
                );
            }
        }
        visit_delete_operand(collector, &expression.argument);
    } else {
        walk::walk_unary_expression(collector, expression);
    }
    collector.metadata_rows.writing = previous;
}

fn visit_delete_operand(collector: &mut ImportCollector, operand: &Expression<'_>) {
    use oxc_ast::ast::ChainElement;
    // Delete evaluates the receiver and the key without reading the immediate property.
    match operand.get_inner_expression() {
        Expression::StaticMemberExpression(member) => {
            visit_static_member_expression_with_getters(collector, member, false);
        }
        Expression::ComputedMemberExpression(member) => {
            visit_computed_member_expression_with_getters(collector, member, false);
        }
        Expression::ChainExpression(chain) => match &chain.expression {
            ChainElement::StaticMemberExpression(member) => {
                visit_static_member_expression_with_getters(collector, member, false);
            }
            ChainElement::ComputedMemberExpression(member) => {
                visit_computed_member_expression_with_getters(collector, member, false);
            }
            ChainElement::TSNonNullExpression(inner) => visit_delete_operand(collector, &inner.expression),
            _ => collector.visit_expression(operand),
        },
        _ => collector.visit_expression(operand),
    }
}

fn visit_new_expression_with_calls(collector: &mut ImportCollector, new: &NewExpression<'_>) {
    visit_new_expression_with_imports_and_calls(collector, new);
}

fn visit_tagged_template_with_receiver(
    collector: &mut ImportCollector,
    tagged: &TaggedTemplateExpression<'_>,
) {
    collector.visit_receiver_tagged(tagged);
}

fn visit_update_expression_with_calls(
    collector: &mut ImportCollector,
    update: &oxc_ast::ast::UpdateExpression<'_>,
) {
    if collector.collects_table_calls() {
        collector
            .table_calls
            .facts
            .data_writes
            .insert(update.span.start);
    }
    collector.record_callable_assignment(
        update.argument.as_assignment_target(),
        None,
        false,
        update.span.end,
    );
    collector.record_replacement_target(
        update.argument.as_assignment_target(),
        ValueExpression::Unknown,
        update.span.end,
    );
    record_assignment_target_writes(
        collector,
        update.argument.as_assignment_target(),
        update.span.start,
        update.span.end,
    );
    // Only super delegation needs the write here. Other updates already
    // have their own write facts and must not emit a second accessor edge.
    let member = assignment_target_member(update.argument.as_assignment_target())
        .filter(|(_, object)| matches!(object, Expression::Super(_)))
        .map(|(span, _)| AssignmentMember { span, reads_value: true });
    let previous = std::mem::replace(&mut collector.assignment_member, member);
    walk::walk_update_expression(collector, update);
    collector.assignment_member = previous;
}

include!("extract_promise_init.rs");
