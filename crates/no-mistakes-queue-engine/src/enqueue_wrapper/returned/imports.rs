use super::context::Context;
use oxc_ast::ast::ImportDeclarationSpecifier;
#[derive(Default)]
pub(crate) struct Pending<'a> {
    pub(crate) slots: no_mistakes_ts_facts::fx::FxHashMap<&'a str, usize>,
    pub(crate) type_only: no_mistakes_ts_facts::fx::FxHashSet<&'a str>,
    pub(super) calls: Vec<(&'a str, usize, Option<Box<Context>>)>,
}

impl<'a> Pending<'a> {
    pub(crate) fn note(&mut self, spec: &ImportDeclarationSpecifier<'a>, next: usize) {
        if !matches!(
            spec,
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(_)
        ) {
            self.slots.entry(spec.local().name.as_str()).or_insert(next);
        }
    }
}
