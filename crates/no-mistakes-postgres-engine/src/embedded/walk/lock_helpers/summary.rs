use super::{
    unwrap_ts_wrappers, EmbeddedSqlCall, Expression, FxHashMap, LockHelpers, ScopeVisitor,
};
use oxc_ast::ast::IdentifierReference;
#[derive(Clone, PartialEq, Eq)]
pub struct Summary {
    pub calls: Vec<Query>,
}
#[derive(Clone, PartialEq, Eq)]
pub struct Query {
    pub span: (u32, u32),
    pub access: ExecutorAccess,
    pub executor: usize,
    pub option_property: Option<Vec<String>>,
    pub condition: Option<(usize, bool)>,
    pub sql: String,
    pub ends_transaction: bool,
    pub line: u32,
    pub parameters: Vec<Parameter>,
}
#[derive(Clone, PartialEq, Eq)]
pub enum Parameter {
    Argument(usize),
    Literal(String),
    Unknown,
}
#[derive(Clone, PartialEq, Eq)]
pub struct Invocation {
    pub accesses: Vec<Option<ExecutorAccess>>,
    pub resolve_helper: bool,
    pub relative_owners: Vec<u32>,
    pub name: String,
    pub executor: usize,
    pub receiver: Option<(usize, String)>,
    pub arguments: Vec<Option<String>>,
    pub call: EmbeddedSqlCall,
    pub span: (u32, u32),
}
impl Invocation {
    pub fn deferred_receiver_escape(&self) -> bool {
        self.resolve_helper
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ExecutorAccess {
    /// The value runs SQL itself: `query(sql)`.
    Callable,
    /// A transaction from a configured factory. The analyzer does not know
    /// which shape the factory returns, so both are accepted.
    Either,
    /// The value runs SQL through `.query(sql)`.
    Object,
}
impl ExecutorAccess {
    pub fn accepts(self, actual: Option<Self>) -> bool {
        actual == Some(self) || actual == Some(Self::Either)
    }
}
impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn lock_helper_access(
        &self,
        expression: &Expression<'_>,
    ) -> Option<ExecutorAccess> {
        match unwrap_ts_wrappers(expression) {
            Expression::Identifier(id) => Some(if self.callback_parameter(id) {
                ExecutorAccess::Either
            } else if super::super::transaction::options::callable(self, expression) {
                ExecutorAccess::Callable
            } else if self.executor_options.follow_callable_transactions
                && self.holds_factory_transaction(id, expression)
            {
                ExecutorAccess::Either
            } else {
                ExecutorAccess::Object
            }),
            Expression::StaticMemberExpression(member)
                if member.property.name == "query" && !member.optional =>
            {
                Some(ExecutorAccess::Callable)
            }
            _ => None,
        }
    }

    fn callback_parameter(&self, id: &IdentifierReference<'_>) -> bool {
        self.binding(id.name.as_str())
            .and_then(|binding| binding.value_identity)
            .is_some_and(|identity| {
                self.scoped
                    .transaction_callbacks
                    .contains(&(identity.get() - 1))
            })
    }

    fn holds_factory_transaction(
        &self,
        id: &IdentifierReference<'_>,
        expression: &Expression<'_>,
    ) -> bool {
        super::super::transaction::factory_transaction(self, id.name.as_str(), id.span.start)
            .is_some()
            || super::super::transaction::options::transaction_alias(self, expression)
    }

    pub(in crate::embedded::walk) fn lock_helper_receiver<'a>(
        &self,
        expression: &'a Expression<'a>,
    ) -> &'a Expression<'a> {
        match unwrap_ts_wrappers(expression) {
            Expression::StaticMemberExpression(member) => &member.object,
            expression => expression,
        }
    }
}
pub(super) fn summaries(helpers: &LockHelpers, _source: &str) -> FxHashMap<String, Summary> {
    helpers
        .iter()
        .map(|(name, helper)| {
            let calls = helper.calls.clone();
            (name.clone(), Summary { calls })
        })
        .collect()
}
