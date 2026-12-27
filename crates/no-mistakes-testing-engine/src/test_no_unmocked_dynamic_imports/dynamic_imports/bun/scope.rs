use super::{execution::sites, Bun, Registration};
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
                registration.collection = true;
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
        for node in semantic.nodes().iter() {
            if let AstKind::ImportExpression(import) = node.kind() {
                let starts = sites(semantic, node.id(), import.span.start);
                if starts.iter().any(|s| s.scope.is_none()) {
                    self.eager.insert(import.span.start);
                }
                if !self.registrations.is_empty() && !starts.is_empty() {
                    self.direct.insert(
                        import.span.start,
                        starts
                            .iter()
                            .map(|s| (s.offset, import.span.start))
                            .collect(),
                    );
                }
            }
        }
        if self.registrations.is_empty() {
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
                for site in sites(semantic, reference.node_id(), start) {
                    self.uses
                        .entry(no_mistakes_ts_facts::ast::js_literal(&import.source).into_owned())
                        .or_default()
                        .push((site.offset, start));
                }
            }
        }
    }

    pub fn active(&self, position: (u32, u32), possible: bool) -> Vec<String> {
        let offset = position.0;
        let collection = self.suites.iter().any(|range| range.contains(&offset));
        let test = self.tests.iter().any(|range| range.contains(&offset));
        let hook = self.hooks.iter().any(|range| range.contains(&offset));
        self.registrations
            .iter()
            .filter(|m| (possible || !m.uncertain) && m.active(position, test, hook, collection))
            .map(|m| m.name.clone())
            .collect()
    }

    // Only collection-time registrations can precede an arbitrary later call.
    pub fn deferred(&self) -> Vec<String> {
        self.active((u32::MAX, u32::MAX), false)
    }
}

impl Registration {
    fn active(&self, position: (u32, u32), test: bool, hook: bool, collection: bool) -> bool {
        let offset = position.0;
        // Bun drains describe callbacks after the test module, before hooks and tests.
        if self.collection {
            return test || hook || (collection && position >= self.after);
        }
        if test
            && self
                .hook
                .as_ref()
                .is_some_and(|range| range.contains(&offset))
        {
            return true;
        }
        match &self.scope {
            Some(range) => range.contains(&offset) && position >= self.after,
            None => test || hook || collection || position >= self.after,
        }
    }
}
