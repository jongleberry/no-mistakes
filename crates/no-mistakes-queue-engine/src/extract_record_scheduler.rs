use super::{effective_member, job_object_site};
use crate::extract_model::ProducerBinding;
use crate::extract_visitor::QueueVisitor;
use no_mistakes_ts_analysis::ts_queues::object_bindings::ObjectBindings;
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectExpression, ObjectPropertyKind};

#[path = "extract_record_scheduler_scope.rs"]
mod scope;

const MAX_TEMPLATE_HOPS: u8 = 8;

pub(crate) fn record_scheduler<'a>(
    visitor: &mut QueueVisitor<'a>,
    call: &CallExpression<'a>,
    binding: &ProducerBinding,
) {
    let first = visitor.facts.producers.len();
    // A spread at or before the template slot can supply the template itself.
    let spread = call
        .arguments
        .iter()
        .take(3)
        .any(|argument| matches!(argument, Argument::SpreadElement(_)));
    if spread {
        let replaced = visitor.receiver_replaced(binding);
        Sink {
            path: visitor.path,
            source: visitor.source,
            names: crate::string_name::Names {
                bindings: &visitor.object_bindings,
                scoping: visitor.scoping,
            },
            facts: &mut visitor.facts,
            call,
            binding,
            replaced,
        }
        .push((None, None), false, false);
    } else if let Some(template) = call
        .arguments
        .get(2)
        .and_then(Argument::as_expression)
        .map(Expression::get_inner_expression)
    {
        record_template(visitor, call, binding, template);
    } else {
        return;
    }
    visitor
        .workers
        .own_producers(first..visitor.facts.producers.len());
}

fn record_template<'a>(
    visitor: &mut QueueVisitor<'a>,
    call: &CallExpression<'a>,
    binding: &ProducerBinding,
    template: &Expression<'a>,
) {
    let replaced = visitor.receiver_replaced(binding);
    let bindings = &visitor.object_bindings;
    let mut sink = Sink {
        path: visitor.path,
        source: visitor.source,
        names: crate::string_name::Names {
            bindings: &visitor.object_bindings,
            scoping: visitor.scoping,
        },
        facts: &mut visitor.facts,
        call,
        binding,
        replaced,
    };
    let members = crate::job_options::FlowReader::<true>::new(bindings).expression(template);
    if let Some(objects) = readable_templates(template, bindings, 0) {
        // Only the job link of a named alternative is uncertain. The queue is certain.
        let job_possible = members.possible_job();
        for object in objects {
            let name = effective_member(object, "name");
            sink.push((Some(object), name), job_possible, true);
        }
        return;
    }
    let object = match template {
        Expression::ObjectExpression(object) => Some(&**object),
        _ => None,
    };
    // Keep an opaque template visible to diagnostics and unmatched-worker checks.
    let names = members.job_exprs();
    for name in names
        .iter()
        .copied()
        .map(Some)
        .chain(names.is_empty().then_some(None))
    {
        sink.push((object, name), members.possible_job(), false);
    }
}

struct Sink<'v, 'a> {
    path: &'v std::path::Path,
    source: &'v str,
    names: crate::string_name::Names<'v, 'a>,
    facts: &'v mut crate::extract_model::FileData,
    call: &'v CallExpression<'a>,
    binding: &'v ProducerBinding,
    replaced: bool,
}

impl<'a> Sink<'_, 'a> {
    fn push(
        &mut self,
        template: (Option<&ObjectExpression<'a>>, Option<&Expression<'a>>),
        job_possible: bool,
        scoped: bool,
    ) {
        let mut site = job_object_site(
            self.binding,
            self.path,
            self.source,
            self.names,
            self.facts,
            self.call,
            template,
        );
        site.scheduler_start = Some(self.call.span.start);
        site.glide_only = true;
        site.possible = self.replaced;
        site.job_possible = job_possible;
        if let (true, Some(object)) = (scoped, template.0) {
            scope::apply(
                &mut site,
                object,
                self.names.bindings,
                &self.facts.const_numbers,
            );
        }
        self.facts.producers.push(site);
    }
}

/// Every object a template can be, when each one is a plain object whose keys are all
/// readable. `None` keeps the caller on the flow reader, which reads what it can of other shapes.
fn readable_templates<'n, 'a>(
    expr: &'n Expression<'a>,
    bindings: &ObjectBindings<'a>,
    hops: u8,
) -> Option<Vec<&'n ObjectExpression<'a>>> {
    if hops > MAX_TEMPLATE_HOPS {
        return None;
    }
    match expr.get_inner_expression() {
        Expression::ObjectExpression(object) => plain_keys(object).then(|| vec![&**object]),
        Expression::ConditionalExpression(branch) => {
            let mut objects = readable_templates(&branch.consequent, bindings, hops + 1)?;
            objects.extend(readable_templates(&branch.alternate, bindings, hops + 1)?);
            Some(objects)
        }
        Expression::Identifier(id) => {
            let binding = bindings.lookup(id.name.as_str(), id.span.start)?;
            if bindings.is_mutated(binding.resolve_at) {
                return None;
            }
            readable_templates(binding.init?, bindings, hops + 1)
        }
        _ => None,
    }
}

fn plain_keys(object: &ObjectExpression<'_>) -> bool {
    object.properties.iter().all(|property| match property {
        ObjectPropertyKind::ObjectProperty(property) => {
            no_mistakes_ts_facts::ast::property_key_name(&property.key).is_some()
        }
        _ => false,
    })
}
