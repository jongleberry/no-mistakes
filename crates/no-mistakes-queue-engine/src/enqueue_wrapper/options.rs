use super::selection::{closed_property, local_value, Selected};
use crate::extract_debounce::{
    check_dedup_value, DebounceTtlVerdict, DEBOUNCE_TTL_KIND, DEBOUNCE_TTL_MESSAGE,
};
use crate::extract_factory::dedup_id_token;
use crate::extract_model::{EnqueuePriority, JobOptionEvidence, LocalCheck};
use crate::extract_visitor::QueueVisitor;
use oxc_ast::ast::Expression;

pub(super) fn evidence<'a>(
    visitor: &QueueVisitor<'a>,
    layers: &[Selected<'a>],
) -> JobOptionEvidence {
    let mut evidence = JobOptionEvidence::default();
    for layer in layers {
        match layer {
            Selected::Missing => {}
            Selected::Unknown => evidence.absorb(&JobOptionEvidence::open()),
            Selected::Value(expr) => match local_value(visitor, expr) {
                Some(expr) => evidence.absorb(&crate::job_options::read_evidence(
                    expr,
                    &visitor.object_bindings,
                )),
                None => evidence.absorb(&JobOptionEvidence::open()),
            },
        }
    }
    evidence
}

pub(super) fn priority<'a>(visitor: &QueueVisitor<'a>, layers: &[Selected<'a>]) -> EnqueuePriority {
    let mut priority = EnqueuePriority::Unprioritized;
    for layer in layers {
        priority = match layer {
            Selected::Missing => priority,
            Selected::Unknown => EnqueuePriority::Dynamic,
            Selected::Value(expr) => local_value(visitor, expr)
                .map(|expr| {
                    crate::extract_priority::from_options_with_default(
                        expr,
                        &visitor.facts.const_numbers,
                        priority,
                    )
                })
                .unwrap_or(EnqueuePriority::Dynamic),
        };
    }
    priority
}

pub(super) enum ResolvedProperty<'a> {
    Missing,
    Unknown,
    Value(&'a Expression<'a>),
}

impl<'a> ResolvedProperty<'a> {
    pub(super) fn expr(self) -> Option<&'a Expression<'a>> {
        match self {
            Self::Value(expr) => Some(expr),
            Self::Missing | Self::Unknown => None,
        }
    }
}

pub(super) fn effective_property<'a>(
    visitor: &QueueVisitor<'a>,
    layers: &[Selected<'a>],
    key: &str,
) -> ResolvedProperty<'a> {
    for layer in layers.iter().rev() {
        let expr = match layer {
            Selected::Missing => continue,
            Selected::Unknown => return ResolvedProperty::Unknown,
            Selected::Value(expr) => *expr,
        };
        let Some(expr) = local_value(visitor, expr) else {
            return ResolvedProperty::Unknown;
        };
        let Expression::ObjectExpression(object) = expr else {
            return ResolvedProperty::Unknown;
        };
        match closed_property(object, key) {
            None => return ResolvedProperty::Unknown,
            Some(Some(value)) => {
                return ResolvedProperty::Value(
                    no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(value),
                );
            }
            Some(None) => {}
        }
    }
    ResolvedProperty::Missing
}

pub(super) fn dedup<'a>(
    visitor: &QueueVisitor<'a>,
    layers: &[Selected<'a>],
    line: usize,
) -> (bool, Vec<LocalCheck>, bool) {
    let value = match effective_property(visitor, layers, "deduplication") {
        ResolvedProperty::Missing => return (false, Vec::new(), false),
        ResolvedProperty::Unknown => return (false, Vec::new(), true),
        ResolvedProperty::Value(value) => value,
    };
    if visitor.tracks_job_token(value) {
        let stable = visitor.active_processor.is_some_and(|processor| {
            visitor
                .wrapper_mutations
                .stable_job_token(value, &visitor.object_bindings, processor)
        });
        return (stable, Vec::new(), !stable);
    }
    if !visitor
        .wrapper_mutations
        .stable(value, &visitor.object_bindings)
    {
        return (false, Vec::new(), true);
    }
    let closed = closed_dedup(value);
    let (checks, abstained) = match check_dedup_value(visitor, value) {
        DebounceTtlVerdict::Clean => (Vec::new(), false),
        DebounceTtlVerdict::Finding => (
            vec![LocalCheck {
                line,
                kind: DEBOUNCE_TTL_KIND.to_string(),
                job: None,
                message: DEBOUNCE_TTL_MESSAGE.to_string(),
            }],
            false,
        ),
        DebounceTtlVerdict::Abstain => (Vec::new(), true),
    };
    (closed && dedup_id_token(visitor, value), checks, abstained)
}

fn closed_dedup<'a>(value: &'a Expression<'a>) -> bool {
    match value {
        Expression::ObjectExpression(object) => closed_property(object, "id").is_some(),
        _ => true,
    }
}
