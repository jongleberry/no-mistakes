use super::helpers::eval_object_slot;
use super::ir::expr_key_repr;
use super::{
    is_direct_client_init, is_global_id, is_sdk_client_class, static_member_key,
    unwrap_keep_non_null, ClientSlot, ClientValue, LocalClientIndex, ResolvedBinding,
};
use crate::ts::imports::TsDynamoImports;
use crate::ts::literals::prop_key_name;
use crate::ts::member_callee_path;
use crate::ts::visit::TsCollector;
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, AssignmentTarget, CallExpression, ChainElement,
    Class, Expression, Function, IdentifierReference, ObjectExpression, ObjectMethodKind,
    ObjectMethodProperty, ObjectPropertyKind, PrivateFieldExpression, ReturnStatement, TSType,
};
use oxc_ast_visit::Visit;
use oxc_syntax::operator::{AssignmentOperator, LogicalOperator};
use oxc_syntax::scope::ScopeFlags;

struct EvalCtx<'a> {
    imports: &'a TsDynamoImports,
    index: &'a LocalClientIndex,
    collector: Option<&'a TsCollector<'a>>,
}

impl EvalCtx<'_> {
    fn class_ctx(&self) -> Option<(u32, bool)> {
        self.collector.and_then(|c| c.current_class)
    }

    fn eval(&self, expr: &Expression<'_>) -> ClientSlot {
        let orig = expr;
        let slot = self.eval_inner(unwrap_keep_non_null(expr));
        if slot.state == ClientValue::Unrelated && self.index.is_cast_client(orig) {
            ClientSlot::unproven()
        } else {
            slot
        }
    }

    fn eval_inner(&self, expr: &Expression<'_>) -> ClientSlot {
        match expr {
            Expression::TSNonNullExpression(n) => self.eval(&n.expression).non_null(),
            Expression::ChainExpression(c) => self.eval_chain(&c.expression, false),
            Expression::AwaitExpression(a) => self.eval(&a.argument).awaited(),
            Expression::SequenceExpression(seq) => seq
                .expressions
                .last()
                .map_or_else(ClientSlot::unrelated, |last| self.eval(last)),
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
                let name = m.property.name.as_str();
                let kr = format!("lit:{name}");
                self.eval_member(&m.object, Some(name), Some(&kr), m.optional)
            }
            Expression::ComputedMemberExpression(m) => {
                let key = static_member_key(&m.expression);
                let kr = expr_key_repr(&m.expression, &self.index.bindings);
                self.eval_member(&m.object, key.as_deref(), kr.as_deref(), m.optional)
            }
            Expression::PrivateFieldExpression(p) => self.eval_private_field(p, p.optional),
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
                let guard = super::guards::extract_client_guard_in_class(
                    &cond.test,
                    self.imports,
                    &self.index.bindings,
                    self.class_ctx(),
                );
                let when_true = self.eval_branch(&cond.consequent, &guard.defined_when_true);
                let when_false = self.eval_branch(&cond.alternate, &guard.defined_when_false);
                when_true.join(&when_false)
            }
            Expression::AssignmentExpression(assign) => self.eval_assign(assign),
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
                let name = m.property.name.as_str();
                let kr = format!("lit:{name}");
                self.eval_member(&m.object, Some(name), Some(&kr), opt || m.optional)
            }
            ChainElement::ComputedMemberExpression(m) => {
                let key = static_member_key(&m.expression);
                let kr = expr_key_repr(&m.expression, &self.index.bindings);
                self.eval_member(&m.object, key.as_deref(), kr.as_deref(), opt || m.optional)
            }
            ChainElement::PrivateFieldExpression(p) => {
                self.eval_private_field(p, opt || p.optional)
            }
        }
    }

    fn eval_call(&self, call: &CallExpression<'_>, optional: bool) -> ClientSlot {
        let callee = unwrap_keep_non_null(&call.callee);
        if let Expression::StaticMemberExpression(m) = callee {
            if let Some(slot) = self.eval_member_call(call, m, optional) {
                return slot;
            }
        }
        if let Expression::Identifier(id) = callee {
            return match self.index.resolve_ref(id) {
                Some(ResolvedBinding::Factory { wrapper, promised }) => {
                    ClientSlot::client_with(wrapper.clone(), *promised).downgrade_optional(optional)
                }
                Some(ResolvedBinding::PassThroughFactory {
                    param_indices,
                    rest_from,
                }) => self.eval_passthrough_call(call, param_indices, *rest_from),
                Some(ResolvedBinding::UnprovenFactory) => ClientSlot::unproven(),
                _ => ClientSlot::unrelated(),
            };
        }
        ClientSlot::unrelated()
    }
}

include!("eval_class.rs");
include!("eval_members.rs");
include!("eval_passthrough.rs");
