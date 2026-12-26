use crate::codebase::ts_source::facts::react_analysis::component::RenderedChild;
use oxc_span::{GetSpan, Span};

/// What one walk of a file found, per component.
pub(crate) struct FileTraitHits {
    pub null_only: crate::fx::FxHashSet<Span>,
    pub uncertain: Vec<Vec<Span>>,
    pub helpers: Vec<Vec<Span>>,
    deferred: Vec<Span>,
    pub(super) nested: Vec<Span>,
    pub has_state: Vec<bool>,
    pub passes_props: Vec<bool>,
    pub uses_memo: Vec<bool>,
    pub uses_context_provider: Vec<bool>,
    pub uses_suspense_jsx: Vec<bool>,
    pub has_props: Vec<bool>,
    pub(crate) children: Vec<Vec<RenderedChild>>,
    /// The children that only the trait report follows.
    pub(crate) followed: Vec<Vec<RenderedChild>>,
}

impl FileTraitHits {
    pub(super) fn field(&mut self, is_static: bool, value: Option<&oxc_ast::ast::Expression<'_>>) {
        if let Some(value) = value.filter(|_| !is_static) {
            self.deferred.push(value.span());
        }
    }

    /// Calls in a nested callback need not run when its outer function runs.
    pub(crate) fn direct(&self, span: Span) -> bool {
        if self
            .deferred
            .iter()
            .any(|field| field.contains_inclusive(span))
        {
            return false;
        }
        let end = self.nested.partition_point(|f| f.start <= span.start);
        self.nested[..end]
            .last()
            .is_none_or(|f| !f.contains_inclusive(span))
    }

    pub(super) fn new(components: usize) -> Self {
        Self {
            null_only: crate::fx::fx_set(),
            uncertain: vec![Vec::new(); components],
            helpers: vec![Vec::new(); components],
            deferred: Vec::new(),
            nested: Vec::new(),
            has_state: vec![false; components],
            passes_props: vec![false; components],
            uses_memo: vec![false; components],
            uses_context_provider: vec![false; components],
            uses_suspense_jsx: vec![false; components],
            has_props: vec![false; components],
            children: vec![Vec::new(); components],
            followed: Vec::new(),
        }
    }
}
