use super::super::traversal::DeclarationTraversal;
use no_mistakes_ts_analysis::ts_queues::object_bindings::{ObjectBinding, ObjectBindings};
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_ast::ast::{
    Expression, LogicalOperator, ObjectExpression, ObjectPropertyKind, UnaryOperator,
};
use oxc_span::GetSpan;

#[path = "job_options_flow_values.rs"]
mod values;
use values::{FlowMembers, Member};

pub(crate) fn read<'node, 'ast, const KEEP_LITERALS: bool>(
    object: &'node ObjectExpression<'ast>,
    bindings: &ObjectBindings<'ast>,
) -> FlowMembers<'node, 'ast> {
    Reader::<KEEP_LITERALS>::new(bindings).object(object)
}

pub(crate) struct Reader<'bindings, 'ast, const KEEP_LITERALS: bool> {
    bindings: &'bindings ObjectBindings<'ast>,
    memo: FxHashMap<u32, FlowMembers<'ast, 'ast>>,
    traversal: DeclarationTraversal,
}

impl<'bindings, 'ast, const KEEP_LITERALS: bool> Reader<'bindings, 'ast, KEEP_LITERALS> {
    pub(crate) fn new(bindings: &'bindings ObjectBindings<'ast>) -> Self {
        Self {
            bindings,
            memo: FxHashMap::default(),
            traversal: DeclarationTraversal::default(),
        }
    }

    pub(crate) fn object<'node>(
        &mut self,
        object: &'node ObjectExpression<'ast>,
    ) -> FlowMembers<'node, 'ast> {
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

    pub(crate) fn expression<'node>(
        &mut self,
        expr: &'node Expression<'ast>,
    ) -> FlowMembers<'node, 'ast> {
        match expr.get_inner_expression() {
            Expression::ObjectExpression(object) => self.object(object),
            Expression::UnaryExpression(op) if op.operator == UnaryOperator::Void => {
                FlowMembers::default()
            }
            Expression::Identifier(id)
                if id.name == "undefined"
                    && ObjectBinding::in_scope(
                        self.bindings.named("undefined"),
                        "undefined",
                        id.span.start,
                    )
                    .is_none() =>
            {
                FlowMembers::default()
            }
            Expression::Identifier(id) => self.binding(id.name.as_str(), expr.span().start),
            Expression::ConditionalExpression(branch) => FlowMembers::conditional::<KEEP_LITERALS>(
                self.expression(&branch.consequent),
                self.expression(&branch.alternate),
            ),
            Expression::LogicalExpression(expr) if expr.operator == LogicalOperator::And => {
                FlowMembers::conditional::<KEEP_LITERALS>(
                    FlowMembers::default(),
                    self.expression(&expr.right),
                )
            }
            literal if literal.is_literal() => FlowMembers::default(),
            _ => FlowMembers::UNKNOWN,
        }
    }

    fn binding(&mut self, name: &str, at: u32) -> FlowMembers<'ast, 'ast> {
        let Some(binding) = self.bindings.lookup(name, at) else {
            return FlowMembers::UNKNOWN;
        };
        let declaration = binding.resolve_at;
        let uncertain = binding.init.is_none() || self.bindings.is_mutated(declaration);
        if uncertain && !KEEP_LITERALS {
            return FlowMembers::UNKNOWN;
        }
        let Some(value) = binding
            .init
            .or_else(|| self.bindings.possible_object(declaration))
        else {
            return FlowMembers::UNKNOWN;
        };
        if let Some(members) = self.memo.get(&declaration) {
            return members.clone();
        }
        let Some(cycle_count) = self.traversal.enter(declaration) else {
            return FlowMembers::UNKNOWN;
        };
        let mut members = self.expression(value);
        if uncertain {
            members.overlay::<KEEP_LITERALS>(FlowMembers::UNKNOWN);
        }
        if self.traversal.complete(declaration, cycle_count) {
            self.memo.insert(declaration, members.clone());
        } else if KEEP_LITERALS {
            // A cyclic declaration cannot supply a static spread override.
            return FlowMembers::UNKNOWN;
        }
        members
    }
}
