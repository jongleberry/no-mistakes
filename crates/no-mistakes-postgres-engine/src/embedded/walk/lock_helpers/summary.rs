use super::*;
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
    Callable,
    Callback,
    Object,
}
impl ExecutorAccess {
    pub fn accepts(self, actual: Option<Self>) -> bool {
        actual == Some(self) || actual == Some(Self::Callback)
    }
}
impl ScopeVisitor<'_> {
    pub(super) fn lock_helper_access(&self, expression: &Expression<'_>) -> Option<ExecutorAccess> {
        match unwrap_ts_wrappers(expression) {
            Expression::Identifier(id) => {
                let callback = self
                    .binding(id.name.as_str())
                    .and_then(|binding| binding.value_identity)
                    .is_some_and(|identity| {
                        self.scoped
                            .transaction_callbacks
                            .contains(&(identity.get() - 1))
                    });
                Some(if callback {
                    ExecutorAccess::Callback
                } else if super::super::transaction::options::callable(self, expression) {
                    ExecutorAccess::Callable
                } else {
                    ExecutorAccess::Object
                })
            }
            Expression::StaticMemberExpression(member)
                if member.property.name == "query" && !member.optional =>
            {
                Some(ExecutorAccess::Callable)
            }
            Expression::ObjectExpression(_)
                if matches!(
                    super::super::transaction::options::receiver(
                        self,
                        expression,
                        &self.executor_options.executor_option_properties,
                    ),
                    Some(Some(_))
                ) =>
            {
                Some(ExecutorAccess::Object)
            }
            _ => None,
        }
    }

    pub(super) fn lock_helper_receiver<'a>(
        &self,
        expression: &'a Expression<'a>,
    ) -> Option<&'a Expression<'a>> {
        match unwrap_ts_wrappers(expression) {
            Expression::StaticMemberExpression(member) => Some(&member.object),
            Expression::ObjectExpression(_) => match super::super::transaction::options::receiver(
                self,
                expression,
                &self.executor_options.executor_option_properties,
            ) {
                Some(Some(receiver)) => Some(receiver),
                _ => None,
            },
            expression => Some(expression),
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
