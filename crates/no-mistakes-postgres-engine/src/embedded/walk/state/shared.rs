use crate::fx::FxHashSet;
use oxc_ast::ast::Program;
use std::cell::{Cell, OnceCell};
use std::collections::HashSet;

#[doc(hidden)]
#[derive(Default)]
pub struct WalkReuseSignals {
    pub saw_using_decl: Cell<bool>,
    pub saw_member_query_text: Cell<bool>,
    pub saw_member_call_or_capture: Cell<bool>,
}

#[doc(hidden)]
#[derive(Default)]
pub struct SharedWalkInputs {
    pub(in crate::embedded::walk) inputs: OnceCell<std::sync::Arc<super::super::handoffs::Inputs>>,
    sql_statement_types: OnceCell<HashSet<String>>,
    forwarded: OnceCell<crate::forwarding::ForwardedFunctions>,
    vitest_it_imports: [OnceCell<FxHashSet<String>>; 2],
    set_intrinsic_safe: [OnceCell<bool>; 2],
    local_arrays: [OnceCell<super::super::local_arrays::LocalArrays>; 2],
}

impl SharedWalkInputs {
    pub(super) fn sql_statement_types(&self, program: &Program<'_>) -> HashSet<String> {
        self.sql_statement_types
            .get_or_init(|| crate::embedded::bindings::sql_statement_type_bindings(program))
            .clone()
    }

    pub(super) fn forwarded(&self, program: &Program<'_>) -> crate::forwarding::ForwardedFunctions {
        self.forwarded
            .get_or_init(|| crate::forwarding::collect(program))
            .clone()
    }

    pub(super) fn vitest_it_imports(
        &self,
        program: &Program<'_>,
        head_calls_only: bool,
    ) -> FxHashSet<String> {
        let slot = usize::from(head_calls_only);
        self.vitest_it_imports[slot]
            .get_or_init(|| super::collected::vitest_imports(program, head_calls_only))
            .clone()
    }

    pub(super) fn set_intrinsic_safe(
        &self,
        program: &Program<'_>,
        source: &str,
        head_calls_only: bool,
    ) -> bool {
        let slot = usize::from(head_calls_only);
        *self.set_intrinsic_safe[slot]
            .get_or_init(|| compute_set_intrinsic_safe(program, source, head_calls_only))
    }

    pub(super) fn local_arrays(
        &self,
        program: &Program<'_>,
        source: &str,
        head_calls_only: bool,
    ) -> super::super::local_arrays::LocalArrays {
        let slot = usize::from(head_calls_only);
        self.local_arrays[slot]
            .get_or_init(|| {
                super::super::local_arrays::LocalArrays::collect(program, source, head_calls_only)
            })
            .clone()
    }
}

pub(super) fn compute_set_intrinsic_safe(
    program: &Program<'_>,
    source: &str,
    head_calls_only: bool,
) -> bool {
    head_calls_only
        || !(source.contains("Set") || source.contains("\\u"))
        || super::super::guarded_sql::intrinsic_safe(program)
}
