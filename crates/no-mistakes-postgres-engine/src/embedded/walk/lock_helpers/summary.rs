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
    pub name: String,
    pub executor: usize,
    pub arguments: Vec<Option<String>>,
    pub call: EmbeddedSqlCall,
    pub span: (u32, u32),
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ExecutorAccess {
    Callable,
    Object,
}
pub(super) fn access(expression: &Expression<'_>) -> Option<ExecutorAccess> {
    match unwrap_ts_wrappers(expression) {
        Expression::Identifier(_) => Some(ExecutorAccess::Object),
        Expression::StaticMemberExpression(member)
            if member.property.name == "query" && !member.optional =>
        {
            Some(ExecutorAccess::Callable)
        }
        _ => None,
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
