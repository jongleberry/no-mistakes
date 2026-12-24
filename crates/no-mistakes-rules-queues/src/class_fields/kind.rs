//! What a field value or type annotation says about queues.
use no_mistakes_ts_analysis::ts_queues::object_bindings::{ObjectBinding, ObjectBindings};
use no_mistakes_ts_facts::fx::FxHashSet;
use oxc_ast::ast::{Expression, TSType, TSTypeName};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Queue,
    Flow,
    /// An alias that ends in a named import. Only cross-file resolution can
    /// tell whether it is a queue.
    Imported,
    Other,
}

/// Local names of the imports that matter.
#[derive(Default)]
pub(super) struct Names {
    pub queues: FxHashSet<String>,
    pub flows: FxHashSet<String>,
    pub factories: FxHashSet<String>,
    pub imports: FxHashSet<String>,
    /// Module constants that copy an import.
    pub import_aliases: FxHashSet<String>,
}

const MAX_ALIASES: u8 = 8;

impl Names {
    /// The kind of value that `note_variable` would see for a variable.
    pub fn kind(&self, value: &Expression<'_>, bindings: &ObjectBindings<'_>, depth: u8) -> Kind {
        match value {
            Expression::NewExpression(new_expr) => match &new_expr.callee {
                Expression::Identifier(id) if self.queues.contains(id.name.as_str()) => Kind::Queue,
                Expression::Identifier(id) if self.flows.contains(id.name.as_str()) => Kind::Flow,
                _ => Kind::Other,
            },
            Expression::CallExpression(call) => match &call.callee {
                Expression::Identifier(id) if self.factories.contains(id.name.as_str()) => {
                    Kind::Queue
                }
                _ => Kind::Other,
            },
            Expression::Identifier(id) if self.may_be_queue(id.name.as_str()) => {
                let name = id.name.as_str();
                match ObjectBinding::in_scope(bindings.named(name), name, id.span.start) {
                    Some(binding) => match binding.init {
                        Some(init) if depth < MAX_ALIASES => {
                            match self.kind(init.get_inner_expression(), bindings, depth + 1) {
                                // A variable alias of a flow producer is not tracked.
                                Kind::Flow => Kind::Other,
                                kind => kind,
                            }
                        }
                        _ => Kind::Other,
                    },
                    None if self.imports.contains(name) => Kind::Imported,
                    None => Kind::Other,
                }
            }
            _ => Kind::Other,
        }
    }

    /// Looking a name up indexes every binding, so a file that cannot make a
    /// queue only looks up names that may stand for an import.
    fn may_be_queue(&self, name: &str) -> bool {
        !(self.queues.is_empty() && self.flows.is_empty() && self.factories.is_empty())
            || self.imports.contains(name)
            || self.import_aliases.contains(name)
    }

    /// Whether any branch of the value constructs a queue.
    pub fn constructs(&self, value: &Expression<'_>, bindings: &ObjectBindings<'_>) -> bool {
        match value.get_inner_expression() {
            Expression::LogicalExpression(logical) => {
                self.constructs(&logical.left, bindings)
                    || self.constructs(&logical.right, bindings)
            }
            Expression::ConditionalExpression(conditional) => {
                self.constructs(&conditional.consequent, bindings)
                    || self.constructs(&conditional.alternate, bindings)
            }
            value @ (Expression::NewExpression(_)
            | Expression::CallExpression(_)
            | Expression::Identifier(_)) => self.kind(value, bindings, 0) == Kind::Queue,
            _ => false,
        }
    }

    /// `Queue`, `Queue<T>`, and unions of it with `null` or `undefined`.
    pub fn is_queue_type(&self, annotation: &TSType<'_>) -> bool {
        match annotation {
            TSType::TSTypeReference(reference) => matches!(
                &reference.type_name,
                TSTypeName::IdentifierReference(id) if self.queues.contains(id.name.as_str())
            ),
            TSType::TSUnionType(union) => {
                let mut members = union.types.iter().filter(|member| {
                    !matches!(
                        member,
                        TSType::TSNullKeyword(_) | TSType::TSUndefinedKeyword(_)
                    )
                });
                members
                    .next()
                    .is_some_and(|member| self.is_queue_type(member))
                    && members.next().is_none()
            }
            TSType::TSParenthesizedType(inner) => self.is_queue_type(&inner.type_annotation),
            _ => false,
        }
    }
}
