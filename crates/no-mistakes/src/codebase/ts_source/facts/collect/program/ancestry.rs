//! Class shapes, only where a declaration file or a `new` can need them.
use super::super::super::TsFactPlan;
use crate::codebase::dependencies::extract::{ImportFacts, InvocationKind};
use crate::codebase::ts_source::facts::ancestry::{self, AncestryFacts};

pub(super) fn collect(
    plan: TsFactPlan,
    program: &oxc_ast::ast::Program<'_>,
    source: &str,
    import_facts: &ImportFacts,
) -> AncestryFacts {
    if plan.function_calls
        && (program.source_type.is_typescript_definition()
            || !import_facts.class_scopes.is_empty()
            || (import_facts.unknown_calls.iter())
                .any(|call| call.invocation == InvocationKind::Construct))
    {
        ancestry::collect(program, source, &import_facts.unknown_calls)
    } else {
        Default::default()
    }
}
