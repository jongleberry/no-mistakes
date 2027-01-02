use crate::extract_model::LocalCheck;
use crate::extract_visitor::QueueVisitor;
use crate::source::line_number;
use no_mistakes_ts_analysis::ts_queues::object_bindings::ObjectBindings;
use no_mistakes_ts_facts::fx::{fx_set, FxHashSet};
use oxc_ast::ast::{CallExpression, Expression, ObjectExpression, ObjectPropertyKind};

const KIND: &str = "scheduler-template-option";

pub(super) fn note_scheduler(visitor: &mut QueueVisitor<'_>, call: &CallExpression<'_>) {
    let Some(index) = template_index(visitor, call) else {
        return;
    };
    let Some(argument) = call
        .arguments
        .get(index)
        .and_then(|argument| argument.as_expression())
    else {
        return;
    };
    let Some(found) = resolve(argument, &visitor.object_bindings, call.span.start, 0) else {
        return;
    };
    let Some(hits) = collect_template(found, visitor.source, &visitor.object_bindings) else {
        return;
    };
    for (name, line) in hits {
        visitor.facts.checks.push(LocalCheck {
            line,
            kind: KIND.to_string(),
            job: None,
            message: format!(
                "`{name}` is set on a job-scheduler template. The scheduler's repeat settings control timing and identity."
            ),
        });
    }
}

fn template_index(visitor: &QueueVisitor<'_>, call: &CallExpression<'_>) -> Option<usize> {
    let callee = no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(&call.callee);
    match callee {
        Expression::StaticMemberExpression(member)
            if member.property.name == "upsertJobScheduler" =>
        {
            Some(2)
        }
        Expression::ComputedMemberExpression(member)
            if no_mistakes_ts_facts::ast::computed_property_name(member).as_deref()
                == Some("upsertJobScheduler") =>
        {
            Some(2)
        }
        Expression::Identifier(id) => {
            let reference = visitor.scoping?.get_reference(id.reference_id.get()?);
            visitor
                .scheduler_factories
                .get(&reference.symbol_id()?)
                .copied()
        }
        _ => None,
    }
}

struct Found<'a> {
    object: &'a ObjectExpression<'a>,
    at: u32,
}

fn resolve<'expr, 'arena: 'expr>(
    expr: &'expr Expression<'expr>,
    bindings: &'expr ObjectBindings<'arena>,
    at: u32,
    depth: u8,
) -> Option<Found<'expr>> {
    if depth > 8 {
        return None;
    }
    let expr = no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(expr);
    match expr {
        Expression::ObjectExpression(object) => Some(Found { object, at }),
        Expression::Identifier(id) => {
            let binding = bindings.stable_binding(id.name.as_str(), at)?;
            resolve(binding.value()?, bindings, binding.resolve_at, depth + 1)
        }
        _ => None,
    }
}

type LocatedOptions<'a> = (&'a Expression<'a>, u32);

fn collect_template<'expr, 'arena: 'expr>(
    found: Found<'expr>,
    source: &str,
    bindings: &'expr ObjectBindings<'arena>,
) -> Option<Vec<(String, usize)>> {
    let mut hits = Vec::new();
    let mut opts = None;
    let mut active_spreads = fx_set();
    collect(
        found,
        source,
        bindings,
        &mut hits,
        Some(&mut opts),
        &mut active_spreads,
    )?;
    if let Some((value, at)) = opts {
        let options = resolve(value, bindings, at, 0)?;
        collect(
            options,
            source,
            bindings,
            &mut hits,
            None,
            &mut active_spreads,
        )?;
    }
    Some(hits)
}

fn collect<'expr, 'arena: 'expr>(
    found: Found<'expr>,
    source: &str,
    bindings: &'expr ObjectBindings<'arena>,
    hits: &mut Vec<(String, usize)>,
    mut opts: Option<&mut Option<LocatedOptions<'expr>>>,
    active_spreads: &mut FxHashSet<u32>,
) -> Option<()> {
    for property in &found.object.properties {
        match property {
            ObjectPropertyKind::SpreadProperty(spread) => {
                let spread = resolve(&spread.argument, bindings, found.at, 0)?;
                let start = spread.object.span.start;
                if !active_spreads.insert(start) {
                    return None;
                }
                collect(
                    spread,
                    source,
                    bindings,
                    hits,
                    opts.as_deref_mut(),
                    active_spreads,
                )?;
                active_spreads.remove(&start);
            }
            ObjectPropertyKind::MethodProperty(property) => {
                hits.extend(
                    no_mistakes_ts_facts::ast::property_key_name(&property.key).and_then(|key| {
                        forbidden(key.as_ref())
                            .then(|| (key.into_owned(), line_number(source, property.span.start)))
                    }),
                );
            }
            ObjectPropertyKind::ObjectProperty(property) => {
                let key = no_mistakes_ts_facts::ast::property_key_name(&property.key)?;
                if key == "opts" {
                    if let Some(opts) = opts.as_deref_mut() {
                        *opts = Some((&property.value, found.at));
                    }
                } else if forbidden(key.as_ref()) {
                    hits.push((key.into_owned(), line_number(source, property.span.start)));
                }
            }
        }
    }
    Some(())
}

fn forbidden(name: &str) -> bool {
    matches!(name, "delay" | "deduplication" | "parent" | "jobId")
}
