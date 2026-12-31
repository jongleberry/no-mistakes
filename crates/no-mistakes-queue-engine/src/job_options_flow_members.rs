use super::super::traversal::DeclarationTraversal;
use crate::extract_helpers::static_string;
use no_mistakes_ts_analysis::ts_queues::object_bindings::ObjectBindings;
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use oxc_span::GetSpan;

#[derive(Clone, Copy, Default)]
enum Member<'node, 'ast> {
    #[default]
    Absent,
    Unknown,
    Possible(&'node Expression<'ast>),
    Value(&'node Expression<'ast>),
}

impl<'node, 'ast> Member<'node, 'ast> {
    fn overlay<const KEEP_LITERALS: bool>(&mut self, next: Self) {
        // For graph reachability an opaque key can preserve an earlier value.
        // Option checks require proof, and absent keys become uncertain in both modes.
        match next {
            Self::Absent => {}
            Self::Unknown if KEEP_LITERALS => {
                *self = self.value().map_or(Self::Unknown, Self::Possible);
            }
            _ => *self = next,
        }
    }

    fn value(self) -> Option<&'node Expression<'ast>> {
        match self {
            Self::Value(value) | Self::Possible(value) => Some(value),
            Self::Absent | Self::Unknown => None,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(crate) struct FlowMembers<'node, 'ast> {
    queue_name: Member<'node, 'ast>,
    job: Member<'node, 'ast>,
    children: Member<'node, 'ast>,
}

impl<'node, 'ast> FlowMembers<'node, 'ast> {
    const UNKNOWN: Self = Self {
        queue_name: Member::Unknown,
        job: Member::Unknown,
        children: Member::Unknown,
    };

    pub(super) fn queue_name(self) -> Option<String> {
        self.queue_name.value().and_then(static_string)
    }

    pub(super) fn job(self) -> Option<String> {
        self.job.value().and_then(static_string)
    }
    pub(crate) fn uncertain_identity(self) -> bool {
        matches!(self.queue_name, Member::Possible(_)) || self.possible_job()
    }
    pub(crate) fn possible_job(self) -> bool {
        matches!(self.job, Member::Possible(_))
    }
    pub(crate) fn possible_children(self) -> bool {
        matches!(self.children, Member::Possible(_))
    }
    pub(crate) fn queue_expr(self) -> Option<&'node Expression<'ast>> {
        self.queue_name.value()
    }
    pub(crate) fn job_expr(self) -> Option<&'node Expression<'ast>> {
        self.job.value()
    }
    pub(crate) fn children(self) -> Option<&'node Expression<'ast>> {
        self.children.value()
    }

    fn overlay<const KEEP_LITERALS: bool>(&mut self, next: Self) {
        self.queue_name.overlay::<KEEP_LITERALS>(next.queue_name);
        self.job.overlay::<KEEP_LITERALS>(next.job);
        self.children.overlay::<KEEP_LITERALS>(next.children);
    }
}

pub(crate) fn read<'node, 'ast, const KEEP_LITERALS: bool>(
    object: &'node ObjectExpression<'ast>,
    bindings: &ObjectBindings<'ast>,
) -> FlowMembers<'node, 'ast> {
    Reader::<KEEP_LITERALS> {
        bindings,
        memo: FxHashMap::default(),
        traversal: DeclarationTraversal::default(),
    }
    .object(object)
}

struct Reader<'bindings, 'ast, const KEEP_LITERALS: bool> {
    bindings: &'bindings ObjectBindings<'ast>,
    memo: FxHashMap<u32, FlowMembers<'ast, 'ast>>,
    traversal: DeclarationTraversal,
}

impl<'ast, const KEEP_LITERALS: bool> Reader<'_, 'ast, KEEP_LITERALS> {
    fn object<'node>(&mut self, object: &'node ObjectExpression<'ast>) -> FlowMembers<'node, 'ast> {
        let mut members = FlowMembers::default();
        for property in &object.properties {
            match property {
                ObjectPropertyKind::ObjectProperty(property) => {
                    let value = Member::Value(&property.value);
                    match no_mistakes_ts_facts::ast::property_key_name(&property.key).as_deref() {
                        Some("queueName") => members.queue_name = value,
                        Some("name") => members.job = value,
                        Some("children") => members.children = value,
                        Some(_) => {}
                        None => members.overlay::<KEEP_LITERALS>(FlowMembers::UNKNOWN),
                    }
                }
                ObjectPropertyKind::MethodProperty(property) => {
                    match no_mistakes_ts_facts::ast::property_key_name(&property.key).as_deref() {
                        Some("queueName") => members.queue_name = Member::Unknown,
                        Some("name") => members.job = Member::Unknown,
                        Some("children") => members.children = Member::Unknown,
                        Some(_) => {}
                        None => members.overlay::<KEEP_LITERALS>(FlowMembers::UNKNOWN),
                    }
                }
                ObjectPropertyKind::SpreadProperty(spread) => {
                    members.overlay::<KEEP_LITERALS>(self.expression(&spread.argument));
                }
            }
        }
        members
    }

    fn expression<'node>(&mut self, expr: &'node Expression<'ast>) -> FlowMembers<'node, 'ast> {
        match expr.get_inner_expression() {
            Expression::ObjectExpression(object) => self.object(object),
            Expression::Identifier(id) => self.binding(id.name.as_str(), expr.span().start),
            _ => FlowMembers::UNKNOWN,
        }
    }

    fn binding(&mut self, name: &str, at: u32) -> FlowMembers<'ast, 'ast> {
        let Some(binding) = self.bindings.lookup(name, at) else {
            return FlowMembers::UNKNOWN;
        };
        let Some(value) = binding.value() else {
            return FlowMembers::UNKNOWN;
        };
        let declaration = binding.resolve_at;
        if let Some(members) = self.memo.get(&declaration) {
            return *members;
        }
        let Some(cycle_count) = self.traversal.enter(declaration) else {
            return FlowMembers::UNKNOWN;
        };
        let members = self.expression(value);
        if self.traversal.complete(declaration, cycle_count) {
            self.memo.insert(declaration, members);
        } else if KEEP_LITERALS {
            // A cyclic declaration cannot supply a static spread override.
            return FlowMembers::UNKNOWN;
        }
        members
    }
}

pub(super) enum ChildBinding<'a> {
    Object(&'a ObjectExpression<'a>),
    Mutated,
    Unknown,
}

pub(super) fn resolve_child_binding<'a>(
    expr: &Expression<'a>,
    bindings: &ObjectBindings<'a>,
) -> ChildBinding<'a> {
    let Expression::Identifier(id) = expr.get_inner_expression() else {
        return ChildBinding::Unknown;
    };
    let mut id = id.as_ref();
    for _ in 0..=8 {
        let Some(binding) = bindings.lookup(id.name.as_str(), id.span.start) else {
            return ChildBinding::Unknown;
        };
        if bindings.is_mutated(binding.resolve_at) {
            return ChildBinding::Mutated;
        }
        let Some(value) = binding.value() else {
            return ChildBinding::Unknown;
        };
        match value.get_inner_expression() {
            Expression::ObjectExpression(object) => return ChildBinding::Object(object),
            Expression::Identifier(next) => id = next.as_ref(),
            _ => return ChildBinding::Unknown,
        }
    }
    ChildBinding::Unknown
}
