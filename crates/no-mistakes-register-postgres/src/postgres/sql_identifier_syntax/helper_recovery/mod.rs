//! Bounded low-only helper facts, collected in the existing parsed-program walk.
mod application;
mod body_demand;
#[doc(hidden)]
pub use application::ApplicationKey;
mod catalog;
mod construction;
pub(super) use no_mistakes_postgres_engine::sql_identifier_syntax::helper_recovery::iterator;
mod locals;
mod project;
mod signatures;
mod transports;
mod validation;
pub(crate) use project::project;
#[cfg(test)]
mod prerequisite_tests;
mod recovered;
mod values;
#[doc(hidden)]
pub use recovered::{ExecutionSite, Recovered};
pub(crate) mod lower;
use super::{span, Span};
use no_mistakes_core::codebase::dependencies::extract::CallableId;
use no_mistakes_core::fx::FxHashMap;
use no_mistakes_postgres_engine::sql_identifier_syntax::helper_recovery::{
    budget, sql_text, state, value,
};
use oxc_ast::ast::{Argument, CallExpression};

#[derive(Clone)]
pub(crate) struct FunctionModel {
    pub id: CallableId,
    pub span: Span,
    pub binding: Option<usize>,
    pub lowered: lower::Lowered,
}
#[derive(Clone)]
pub(crate) struct CallModel {
    pub span: Span,
    pub construction: bool,
    pub callee: Option<usize>,
    pub members: Vec<String>,
    pub arguments: Vec<lower::Lowered>,
    pub caller: Option<CallableId>,
}
#[derive(Clone)]
pub(crate) struct LocalModel {
    pub declaration: Span,
    pub initializer: Span,
    pub lowered: lower::Lowered,
}

// Even a one-profile file reserves several key slots per B-tree node. Share
// the full options across the indexes and keep lookups by borrowed value.
type ProfileIndex<T> = std::collections::BTreeMap<
    std::sync::Arc<super::EmbeddedSqlOptions>,
    no_mistakes_core::fx::FxHashSet<T>,
>;

#[derive(Default)]
pub(crate) struct FileModels {
    pub dynamic_scope: bool,
    pub iterators: FxHashMap<
        CallableId,
        Vec<crate::postgres::embedded::walk::resolve::functions::provenance::RecoveredSql>,
    >,
    pub stack: Vec<CallableId>,
    pub binding_functions: FxHashMap<usize, Option<CallableId>>,
    pub argument_owners: FxHashMap<Span, usize>,
    pub functions: FxHashMap<CallableId, FunctionModel>,
    pub signatures: FxHashMap<CallableId, Vec<Option<usize>>>,
    pub callbacks: FxHashMap<usize, Vec<Option<usize>>>,
    pub signature_functions: FxHashMap<usize, Option<CallableId>>,
    pub calls: Vec<CallModel>,
    pub locals: FxHashMap<usize, LocalModel>,
    pub executors: ProfileIndex<usize>,
    // Only factory membership is queried. Empty sets need no entry.
    pub factories: ProfileIndex<usize>,
    pub sinks: ProfileIndex<Span>,
    pub writes: no_mistakes_core::fx::FxHashSet<usize>,
}
impl FileModels {
    pub fn local(
        &mut self,
        declaration: &oxc_ast::ast::VariableDeclaration<'_>,
        ctx: &lower::Context<'_>,
    ) {
        locals::collect(self, declaration, ctx);
    }
    pub fn call(
        &mut self,
        call: &CallExpression<'_>,
        ctx: &lower::Context<'_>,
        lower_arguments: bool,
    ) {
        if super::chain(&call.callee)
            .is_some_and(|(_, parts)| parts.last().is_some_and(|part| part == "eval"))
        {
            self.dynamic_scope = true;
        }
        if call.optional
            || call
                .arguments
                .iter()
                .any(|arg| matches!(arg, Argument::SpreadElement(_)))
        {
            return;
        }
        let chain = super::chain(&call.callee);
        let callee_span = chain.as_ref().map(|(root, _)| *root);
        let callee = callee_span.and_then(|at| ctx.bindings.id(oxc_span::Span::new(at.0, at.1)));
        let members = chain.map_or(Vec::new(), |(_, parts)| parts.into_iter().skip(1).collect());
        self.calls.push(CallModel {
            span: span(call.span),
            construction: false,
            callee,
            members,
            caller: self.stack.last().copied(),
            arguments: call
                .arguments
                .iter()
                .filter_map(Argument::as_expression)
                .map(|arg| {
                    if lower_arguments {
                        lower::expression(arg, ctx)
                    } else {
                        lower::opaque_expression(arg, ctx)
                    }
                })
                .collect(),
        });
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod replay_tests;

#[cfg(test)]
mod precision_tests;

#[cfg(test)]
mod coverage_tests;

#[cfg(test)]
mod body_demand_tests;
#[cfg(test)]
mod model_demand_tests;
#[cfg(test)]
mod module_demand_tests;

#[cfg(test)]
#[path = "tests/abrupt.rs"]
mod abrupt_tests;
#[cfg(test)]
#[path = "tests/locals.rs"]
mod locals_tests;
#[cfg(test)]
mod patch_budget_tests;
#[cfg(test)]
mod patch_catalog_tests;
#[cfg(test)]
mod patch_support_tests;
#[cfg(test)]
mod predicate_tests;
#[cfg(test)]
mod switch_tests;

#[cfg(test)]
mod lowering_fixture_tests;

#[cfg(test)]
mod real_catalog_fixture_tests;

#[cfg(test)]
mod cov_p2_budget_tests;
#[cfg(test)]
mod cov_p2_catalog_tests;
