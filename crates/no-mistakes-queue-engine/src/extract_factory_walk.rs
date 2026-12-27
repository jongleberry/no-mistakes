use crate::extract_helpers::{binding_name, JobFrame};
use crate::extract_visitor::QueueVisitor;
use oxc_ast::ast::{
    ArrowFunctionExpression, BindingPattern, FormalParameters, Function, SwitchStatement,
};
use oxc_ast_visit::{walk, Visit};

pub(crate) fn visit_function<'a>(
    visitor: &mut QueueVisitor<'a>,
    func: &Function<'a>,
    flags: oxc_syntax::scope::ScopeFlags,
) {
    // A top-level callable can be the imported processor. A nested callback
    // counts only when it notes a job, so `.map((x) => x)` does not open the file.
    if visitor.function_stack.is_empty() {
        crate::job_options::note_factory_function(visitor, func);
        visitor.top_level_callables += 1;
    }
    visitor.function_stack.push(func.span.start);
    let numbers = visitor.facts.const_numbers.clone();
    let frames = visitor.job_frames.clone();
    if let Some(id) = &func.id {
        super::scope::mask_name(visitor, id.name.as_str());
        visitor.facts.const_numbers.remove(id.name.as_str());
    }
    super::dedup::mask_parameters(visitor, &func.params);
    crate::number_scope::hide_params(visitor, &func.params);
    let worker = visitor.enter_worker(func.span);
    visitor.note_rate_limit_function(func);
    let previous = enter_job(visitor, &func.params, func.span);
    walk::walk_function(visitor, func, flags);
    visitor.active_processor = previous;
    visitor.job_frames = frames;
    visitor.facts.const_numbers = numbers;
    if worker {
        visitor.workers.leave();
    }
    visitor.function_stack.pop();
}

pub(crate) fn visit_arrow<'a>(visitor: &mut QueueVisitor<'a>, arrow: &ArrowFunctionExpression<'a>) {
    if visitor.function_stack.is_empty() {
        visitor.top_level_callables += 1;
    }
    visitor.function_stack.push(arrow.span.start);
    let numbers = visitor.facts.const_numbers.clone();
    let frames = visitor.job_frames.clone();
    super::dedup::mask_parameters(visitor, &arrow.params);
    crate::number_scope::hide_params(visitor, &arrow.params);
    let worker = visitor.enter_worker(arrow.span);
    visitor.note_rate_limit_parameters(arrow.span, &arrow.params);
    let previous = enter_job(visitor, &arrow.params, arrow.span);
    crate::extract_processor::note_return(visitor, arrow.get_expression());
    walk::walk_arrow_function_expression(visitor, arrow);
    visitor.active_processor = previous;
    visitor.job_frames = frames;
    visitor.facts.const_numbers = numbers;
    if worker {
        visitor.workers.leave();
    }
    visitor.function_stack.pop();
}

pub(crate) fn visit_switch<'a>(visitor: &mut QueueVisitor<'a>, stmt: &SwitchStatement<'a>) {
    let tracks = visitor.tracks_job_name(&stmt.discriminant);
    super::super::extract_processor::note_switch(visitor, stmt);
    if !tracks {
        visitor.visit_expression(&stmt.discriminant);
    }
    let numbers = visitor.facts.const_numbers.clone();
    for case in &stmt.cases {
        crate::number_scope::hide_statements(visitor, &case.consequent);
    }
    let mut reaching = Vec::new();
    let case_numbers = visitor.facts.const_numbers.clone();
    for case in &stmt.cases {
        visitor.facts.const_numbers.clone_from(&case_numbers);
        let label = tracks
            .then(|| {
                case.test.as_ref().and_then(|test| {
                    crate::extract_helpers::literal_expr(test, &visitor.const_strings)
                })
            })
            .flatten();
        let previous = visitor.current_case.clone();
        if label.is_some() {
            reaching.extend(label.iter().cloned());
            visitor.current_case = label;
        }
        if let Some(test) = &case.test {
            visitor.visit_expression(test);
        }
        if tracks {
            std::mem::swap(&mut visitor.sweep_labels, &mut reaching);
        }
        crate::number_scope::prepare_statements(visitor, &case.consequent);
        for statement in &case.consequent {
            visitor.visit_statement(statement);
            if tracks && crate::single_flight::terminates(statement) {
                visitor.sweep_labels.clear();
            }
        }
        if tracks {
            std::mem::swap(&mut visitor.sweep_labels, &mut reaching);
        }
        visitor.current_case = previous;
    }
    visitor.facts.const_numbers = numbers;
}

fn enter_job(
    visitor: &mut QueueVisitor<'_>,
    params: &FormalParameters<'_>,
    span: oxc_span::Span,
) -> Option<u32> {
    let previous = visitor.active_processor;
    let processor = claim_processor(visitor, span);
    if processor {
        visitor.active_processor = Some(span.start);
        crate::extract_processor::check_input(visitor, params);
    }
    visitor.job_frames.extend(job_frame(params, processor));
    previous
}

/// The outermost function inside a processor argument is the processor, so a
/// parenthesized, cast, or call-wrapped callback still gets the first-parameter
/// fallback. A nested callback does not: its span was already claimed.
fn claim_processor(visitor: &mut QueueVisitor<'_>, span: oxc_span::Span) -> bool {
    let Some(index) = visitor
        .processor_spans
        .iter()
        .enumerate()
        .filter(|(_, record)| span.start >= record.0 && span.end <= record.1)
        .min_by_key(|(_, record)| record.1.saturating_sub(record.0))
        .map(|(index, _)| index)
    else {
        return false;
    };
    if visitor.claimed_processors.contains(&index) {
        return false;
    }
    visitor.claimed_processors.push(index);
    true
}

/// A named `job` parameter creates a frame in any function. Only a processor
/// can use the first parameter as a fallback.
fn job_frame(params: &FormalParameters<'_>, processor: bool) -> Option<JobFrame> {
    let named = params
        .items
        .iter()
        .find(|param| binding_name(&param.pattern).as_deref() == Some("job"));
    let pattern = if let Some(param) = named {
        &param.pattern
    } else if processor {
        &params.items.first()?.pattern
    } else {
        return None;
    };
    frame_from_pattern(pattern)
}

fn frame_from_pattern(pattern: &BindingPattern<'_>) -> Option<JobFrame> {
    match pattern {
        BindingPattern::BindingIdentifier(id) => Some(JobFrame {
            object: Some(id.name.as_str().to_string()),
            ..JobFrame::default()
        }),
        BindingPattern::ObjectPattern(object) => {
            let mut frame = JobFrame::default();
            for property in &object.properties {
                let Some(key) = no_mistakes_ts_facts::ast::property_key_name(&property.key)
                    .filter(|_| !property.key.is_computed())
                else {
                    continue;
                };
                let Some(name) = bound_ident(&property.value) else {
                    continue;
                };
                match key.as_ref() {
                    "name" => frame.name_idents.push(name.to_string()),
                    "id" | "deduplicationId" => frame.id_idents.push(name.to_string()),
                    _ => {}
                }
            }
            (!frame.name_idents.is_empty() || !frame.id_idents.is_empty()).then_some(frame)
        }
        _ => None,
    }
}

fn bound_ident<'a>(pattern: &'a BindingPattern<'a>) -> Option<&'a str> {
    match pattern {
        BindingPattern::BindingIdentifier(id) => Some(id.name.as_str()),
        BindingPattern::AssignmentPattern(assignment) => bound_ident(&assignment.left),
        _ => None,
    }
}
