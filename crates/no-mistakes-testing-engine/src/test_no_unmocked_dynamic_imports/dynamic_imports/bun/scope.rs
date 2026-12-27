use super::{Bun, Registration};
use oxc_ast::AstKind;
use oxc_semantic::Semantic;
use oxc_span::GetSpan;

impl Bun {
    pub(super) fn classify(&mut self, semantic: &Semantic<'_>) {
        for registration in &mut self.registrations {
            let Some(scope) = &registration.scope else {
                continue;
            };
            if self.suites.contains(scope) {
                // describe executes during collection, before even earlier sibling tests.
                registration.scope = None;
            } else if self.hooks.contains(scope) {
                registration.hook = Some(
                    self.suites
                        .iter()
                        .filter(|s| s.contains(&scope.start))
                        .max_by_key(|s| s.start)
                        .cloned()
                        .unwrap_or(0..u32::MAX),
                );
            }
        }
        if !self.registrations.iter().any(|m| m.hook.is_some()) {
            return;
        }
        // A sibling test that never references this loader cannot exercise it.
        // Preserve every use, including uses via different named bindings.
        let nodes = semantic.nodes();
        let scopes = semantic.scoping();
        for id in scopes.symbol_ids() {
            let decl = scopes.symbol_declaration(id);
            let AstKind::ImportDeclaration(import) = nodes.parent_kind(decl) else {
                continue;
            };
            if import.import_kind.is_type() || import.source.value == "bun:test" {
                continue;
            }
            for reference in scopes.get_resolved_references(id) {
                let start = nodes.get_node(reference.node_id()).span().start;
                self.uses
                    .entry(no_mistakes_ts_facts::ast::js_literal(&import.source).into_owned())
                    .or_default()
                    .push(start);
            }
        }
    }

    pub fn active(&self, offset: u32) -> Vec<String> {
        let test = self.tests.iter().any(|range| range.contains(&offset));
        self.registrations
            .iter()
            .filter(|m| m.active(offset, test))
            .map(|m| m.name.clone())
            .collect()
    }

    pub fn deferred(&self) -> Vec<String> {
        self.registrations
            .iter()
            .filter(|m| {
                m.scope.is_none()
                    || (self.tests.is_empty() && m.hook == Some(0..u32::MAX))
                    || (!self.tests.is_empty()
                        && self.tests.iter().all(|test| {
                            m.scope.as_ref() == Some(test) || m.active(test.start, true)
                        }))
            })
            .map(|m| m.name.clone())
            .collect()
    }

    pub fn for_uses(&self, offsets: &[u32]) -> Vec<String> {
        self.registrations
            .iter()
            .filter(|m| {
                offsets.iter().all(|&offset| {
                    let test = self.tests.iter().any(|range| range.contains(&offset));
                    m.active(offset, test)
                })
            })
            .map(|m| m.name.clone())
            .collect()
    }
}

impl Registration {
    fn active(&self, offset: u32, test: bool) -> bool {
        if test
            && self
                .hook
                .as_ref()
                .is_some_and(|range| range.contains(&offset))
        {
            return true;
        }
        match &self.scope {
            Some(range) => range.contains(&offset) && offset >= self.after,
            None => test || offset >= self.after,
        }
    }
}

// Only a direct, unconditional call of this declaration runs its body at module load.
pub(super) fn setup_call(
    semantic: &Semantic<'_>,
    function: &oxc_ast::ast::Function<'_>,
) -> Option<u32> {
    let id = function.id.as_ref()?.symbol_id.get()?;
    let scopes = semantic.scoping();
    let nodes = semantic.nodes();
    if function.r#async || function.generator || scopes.symbol_is_mutated(id) {
        return None;
    }
    scopes
        .get_resolved_references(id)
        .filter_map(|reference| {
            let mut ancestors = nodes.ancestor_kinds(reference.node_id());
            let AstKind::CallExpression(call) = ancestors.next()? else {
                return None;
            };
            if call.callee.span().start != nodes.get_node(reference.node_id()).span().start {
                return None;
            }
            matches!(
                (ancestors.next(), ancestors.next()),
                (
                    Some(AstKind::ExpressionStatement(_)),
                    Some(AstKind::Program(_))
                )
            )
            .then_some(call.span.end)
        })
        .min()
}
