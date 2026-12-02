use super::names::FromScope;
use sqlparser::ast::TableFactor;
use std::ops::Range;

pub(super) struct SourceScope {
    pub(super) factor: *const TableFactor,
    pub(super) restriction: ScopeRestriction,
    pub(super) join_group: bool,
}

pub(super) struct ScopeRestriction {
    start: usize,
    previous: Vec<Range<usize>>,
}

impl ScopeRestriction {
    pub(super) fn enter(
        scopes: &mut [FromScope],
        own_inputs_only: bool,
        visible: Range<usize>,
    ) -> Self {
        let start = if own_inputs_only {
            scopes
                .iter()
                .rposition(|scope| !scope.join_group)
                .expect("select scope")
        } else {
            scopes.len() - 1
        };
        let previous = scopes[start..]
            .iter_mut()
            .map(|scope| std::mem::take(&mut scope.visible))
            .collect();
        scopes.last_mut().expect("source scope").visible = visible;
        Self { start, previous }
    }

    pub(super) fn restore(self, scopes: &mut [FromScope]) {
        for (scope, visible) in scopes[self.start..].iter_mut().zip(self.previous) {
            scope.visible = visible;
        }
    }
}
