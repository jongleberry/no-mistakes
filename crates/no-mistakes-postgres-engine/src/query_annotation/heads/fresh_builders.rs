//! Closed local bindings whose every assigned value has a fresh literal head.
use super::{assignments::Context, bindings::Bindings, syntax::Syntax, HeadProof, Span};
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::module_facts::TypeScriptModuleFacts;
mod collect;
mod proofs;

pub(super) struct Root {
    tags: Vec<Span>,
    helpers: Vec<Span>,
    self_receivers: Vec<Span>,
}
pub(super) struct Initial {
    root: Root,
    span: Span,
    context: Context,
}
#[derive(Default)]
pub(super) struct Candidates {
    declarations: FxHashMap<Span, Initial>,
    writes: FxHashMap<Span, Root>,
    self_receiver_writes: FxHashMap<Span, Span>,
}
impl Candidates {
    pub fn trusted_initializer(
        &self,
        declaration: Span,
        syntax: &Syntax,
        bindings: &Bindings<'_>,
    ) -> bool {
        self.declarations.get(&declaration).is_some_and(|initial| {
            initial.context.repeated.is_none()
                && bindings.declaration_safe(initial.span)
                && proofs::trusted(&initial.root, syntax, bindings)
        })
    }
    pub fn references(&self) -> impl Iterator<Item = Span> + '_ {
        self.declarations
            .values()
            .map(|initial| &initial.root)
            .chain(self.writes.values())
            .flat_map(|root| {
                root.tags
                    .iter()
                    .copied()
                    .chain(root.helpers.iter().copied())
            })
    }
}
pub(super) fn proofs(
    syntax: &Syntax,
    bindings: &Bindings<'_>,
    module: Option<&TypeScriptModuleFacts>,
    executors: &FxHashSet<Span>,
    deferred: &mut Vec<super::effects::Conditional>,
) -> Vec<(Span, HeadProof)> {
    module.map_or_else(Vec::new, |module| {
        proofs::collect(syntax, bindings, module, executors, deferred)
    })
}
