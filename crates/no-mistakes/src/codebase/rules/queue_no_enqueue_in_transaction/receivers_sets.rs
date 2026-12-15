use super::FileEnv;
use crate::codebase::dependencies::extract::{CallableId, ValueExpression};
use crate::fx::FxHashSet;

impl FileEnv<'_> {
    pub(in super::super) fn local_callable(&self, scope: usize, name: &str) -> Option<CallableId> {
        self.local_callables.get(&(scope, name)).copied()
    }

    pub(in super::super) fn is_promise_settler_param(
        &self,
        owner: Option<CallableId>,
        expr: &ValueExpression,
    ) -> bool {
        let Some(owner) = owner else {
            return false;
        };
        matches!(expr, ValueExpression::Named { name, scope: Some(scope), .. }
            if self.promise_settler_params.contains(&(owner, *scope, name.as_str())))
    }
}

impl FileEnv<'_> {
    pub(in super::super) fn has_member_write(
        &self,
        scope: usize,
        name: &str,
        member: &str,
    ) -> bool {
        self.written_members.contains(&(scope, name, Some(member)))
            || self.written_members.contains(&(scope, name, None))
    }
}

// A single bare reference must be the use being checked. Passing a value
// elsewhere, writing a property or sharing it with another alias spends an
// additional reference and prevents this proof.
pub(in super::super) fn single_uses<'a>(
    file: &'a super::TsFileFacts,
    arrays: &FxHashSet<CallableId>,
) -> FxHashSet<(usize, &'a str)> {
    if arrays.is_empty() {
        return FxHashSet::default();
    }
    let mut seen = FxHashSet::default();
    let mut shared = FxHashSet::default();
    for reference in &file.symbol_references {
        if let Some(scope) = reference.callee_binding_scope {
            let key = (scope, reference.callee.as_str());
            if !seen.insert(key) {
                shared.insert(key);
            }
        }
    }
    seen.retain(|key| !shared.contains(key));
    seen
}
