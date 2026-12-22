use super::helpers::eval_object_slot;
use super::{
    is_direct_client_init, is_sdk_client_class, static_member_key, unwrap_keep_non_null,
    ClientSlot, ClientValue, LocalClientIndex, ResolvedBinding,
};
use crate::ts::imports::TsDynamoImports;
use crate::ts::literals::prop_key_name;
use crate::ts::member_callee_path;
use crate::ts::visit::TsCollector;
use oxc_ast::ast::{
    CallExpression, ChainElement, Expression, IdentifierReference, ObjectExpression,
    ObjectPropertyKind,
};
use oxc_syntax::operator::LogicalOperator;

struct EvalCtx<'a> {
    imports: &'a TsDynamoImports,
    index: &'a LocalClientIndex,
    collector: Option<&'a TsCollector<'a>>,
}

impl EvalCtx<'_> {
    fn eval(&self, expr: &Expression<'_>) -> ClientSlot {
        let expr = unwrap_keep_non_null(expr);
        match expr {
            Expression::TSNonNullExpression(n) => self.eval(&n.expression).non_null(),
            Expression::ChainExpression(c) => self.eval_chain(&c.expression, false),
            Expression::AwaitExpression(a) => {
                if self.eval(&a.argument).state != ClientValue::Unrelated {
                    ClientSlot::unproven()
                } else {
                    ClientSlot::unrelated()
                }
            }
            Expression::NewExpression(_) => {
                if is_direct_client_init(expr, self.imports, &self.index.bindings) {
                    ClientSlot::sdk_client()
                } else {
                    ClientSlot::unrelated()
                }
            }
            Expression::CallExpression(call) => self.eval_call(call, call.optional),
            Expression::Identifier(id) => {
                if self.imports.custom_wrappers.contains(id.name.as_str()) {
                    return ClientSlot::wrapper(id.name.as_str().to_owned());
                }
                self.lookup_id(id)
            }
            Expression::StaticMemberExpression(m) => {
                if let Some(path) = member_callee_path(expr) {
                    if self.imports.custom_wrappers.contains(&path) {
                        return ClientSlot::wrapper(path);
                    }
                }
                self.eval_member(&m.object, Some(m.property.name.as_str()), m.optional)
            }
            Expression::ComputedMemberExpression(m) => {
                let key = static_member_key(&m.expression);
                self.eval_member(&m.object, key.as_deref(), m.optional)
            }
            Expression::LogicalExpression(log) => match log.operator {
                LogicalOperator::Coalesce | LogicalOperator::Or => {
                    self.eval(&log.left).coalesce(self.eval(&log.right))
                }
                LogicalOperator::And => {
                    if self.eval(&log.right).state != ClientValue::Unrelated {
                        ClientSlot::unproven()
                    } else {
                        ClientSlot::unrelated()
                    }
                }
            },
            Expression::ConditionalExpression(cond) => {
                let guard = super::guards::extract_client_guard(
                    &cond.test,
                    self.imports,
                    &self.index.bindings,
                );
                let when_true = self.eval_branch(&cond.consequent, &guard.defined_when_true);
                let when_false = self.eval_branch(&cond.alternate, &guard.defined_when_false);
                when_true.join(&when_false)
            }
            _ => ClientSlot::unrelated(),
        }
    }

    fn lookup_id(&self, id: &IdentifierReference<'_>) -> ClientSlot {
        if let Some(collector) = self.collector {
            return collector.lookup_client_slot(id.name.as_str());
        }
        match self.index.resolve_ref(id) {
            Some(ResolvedBinding::Client(slot)) => slot.clone(),
            _ => ClientSlot::unrelated(),
        }
    }

    fn eval_branch(&self, expr: &Expression<'_>, narrowed: &[String]) -> ClientSlot {
        if let (Some(_), Expression::Identifier(id)) = (self.collector, unwrap_keep_non_null(expr))
        {
            if narrowed.iter().any(|n| n == id.name.as_str()) {
                let mut slot = self.lookup_id(id);
                if slot
                    .binding
                    .is_none_or(|b| !self.index.is_captured_mutated(b))
                {
                    slot.narrow_defined();
                }
                return slot;
            }
        }
        self.eval(expr)
    }

    fn eval_chain(&self, chain: &ChainElement<'_>, opt: bool) -> ClientSlot {
        match chain {
            ChainElement::TSNonNullExpression(n) => self.eval(&n.expression).non_null(),
            ChainElement::CallExpression(call) => self.eval_call(call, opt || call.optional),
            ChainElement::StaticMemberExpression(m) => {
                self.eval_member(&m.object, Some(m.property.name.as_str()), opt || m.optional)
            }
            ChainElement::ComputedMemberExpression(m) => {
                let key = static_member_key(&m.expression);
                self.eval_member(&m.object, key.as_deref(), opt || m.optional)
            }
            ChainElement::PrivateFieldExpression(_) => ClientSlot::unrelated(),
        }
    }

    fn eval_call(&self, call: &CallExpression<'_>, optional: bool) -> ClientSlot {
        let callee = unwrap_keep_non_null(&call.callee);
        if let Expression::StaticMemberExpression(m) = callee {
            if m.property.name == "from"
                && is_sdk_client_class(&m.object, self.imports, &self.index.bindings)
            {
                return ClientSlot::sdk_client().downgrade_optional(optional || m.optional);
            }
            if m.property.name == "get" {
                if let Expression::Identifier(pool) = unwrap_keep_non_null(&m.object) {
                    return match self.index.resolve_ref(pool) {
                        Some(ResolvedBinding::Map(w)) => ClientSlot::maybe_with_wrapper(w.clone()),
                        Some(ResolvedBinding::UnprovenMap) => ClientSlot::unproven(),
                        _ => ClientSlot::unrelated(),
                    };
                }
            }
        }
        if let Expression::Identifier(id) = callee {
            return match self.index.resolve_ref(id) {
                Some(ResolvedBinding::Factory(w)) => {
                    ClientSlot::client_with_wrapper(w.clone()).downgrade_optional(optional)
                }
                Some(ResolvedBinding::UnprovenFactory) => ClientSlot::unproven(),
                _ => ClientSlot::unrelated(),
            };
        }
        ClientSlot::unrelated()
    }
}

include!("eval_members.rs");

impl TsCollector<'_> {
    pub(in crate::ts) fn eval_client_expr(&self, expr: &Expression<'_>) -> ClientSlot {
        EvalCtx {
            imports: &self.imports,
            index: &self.local_clients,
            collector: Some(self),
        }
        .eval(expr)
    }

    pub(super) fn eval_object_member(
        &self,
        object: &Expression<'_>,
        key: Option<&str>,
        opt: bool,
    ) -> ClientSlot {
        EvalCtx {
            imports: &self.imports,
            index: &self.local_clients,
            collector: Some(self),
        }
        .eval_member(object, key, opt)
    }
}

pub(super) fn eval_with_index(
    index: &LocalClientIndex,
    imports: &TsDynamoImports,
    init: &Expression<'_>,
    span_start: u32,
) -> ClientSlot {
    EvalCtx {
        imports,
        index,
        collector: None,
    }
    .eval(init)
    .with_binding(index.binding_id(span_start))
}
