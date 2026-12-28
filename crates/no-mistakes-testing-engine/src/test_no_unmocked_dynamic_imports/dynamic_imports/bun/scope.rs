use super::{
    execution::sites,
    references::{call_reference, escape_reference},
    Bun, LoaderCall, Registration,
};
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
            } else if let Some((_, each)) = self.hooks.iter().find(|(range, _)| range == scope) {
                registration.hook = Some((
                    self.suites
                        .iter()
                        .filter(|s| s.contains(&scope.start))
                        .max_by_key(|s| s.start)
                        .cloned()
                        .unwrap_or(0..u32::MAX),
                    *each,
                ));
            }
        }
        let nodes = semantic.nodes();
        let scopes = semantic.scoping();
        for node in nodes.iter() {
            if let AstKind::ImportExpression(import) = node.kind() {
                if let Some(name) = super::references::isolated_export(semantic, node.id()) {
                    self.isolated_exports.insert(import.span.start, name);
                }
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
        let record_uses = self.imported;
        // A sibling test that never references this loader cannot exercise it.
        // Preserve every use, including uses via different named bindings.
        for id in scopes.symbol_ids() {
            let decl = scopes.symbol_declaration(id);
            let AstKind::ImportDeclaration(import) = nodes.parent_kind(decl) else {
                continue;
            };
            if import.import_kind.is_type()
                || import.source.value == "bun:test"
                || matches!(nodes.kind(decl), AstKind::ImportSpecifier(s) if s.import_kind.is_type())
            {
                continue;
            }
            let (namespace, name) = match nodes.kind(decl) {
                AstKind::ImportSpecifier(specifier) => {
                    (false, specifier.imported.name().to_string())
                }
                AstKind::ImportDefaultSpecifier(_) => (false, "default".to_string()),
                AstKind::ImportNamespaceSpecifier(_) => (true, "*".to_string()),
                _ => continue,
            };
            let specifier = no_mistakes_ts_facts::ast::js_literal(&import.source).into_owned();
            // A missing reader is not evidence that an imported export was discarded.
            let mut readers = scopes.get_resolved_references(id).peekable();
            if readers.peek().is_some() && readers.all(|r| {
                matches!(nodes.parent_kind(r.node_id()), AstKind::UnaryExpression(u) if u.operator.is_void())
            }) {
                self.discarded.insert(scopes.symbol_name(id).to_string());
            }
            for reference in scopes.get_resolved_references(id) {
                let start = nodes.get_node(reference.node_id()).span().start;
                let called = call_reference(semantic, reference.node_id());
                let member = super::wrappers::called_member(semantic, reference.node_id());
                let mut callers = Vec::new();
                let potential =
                    called || escape_reference(semantic, reference.node_id(), namespace);
                let mut initializer = None;
                let mut escaped_initializer = false;
                for site in sites(semantic, reference.node_id(), start) {
                    if record_uses {
                        self.uses
                            .entry(specifier.clone())
                            .or_default()
                            .push((site.offset, start));
                    }
                    if let Some(function) = site.function {
                        callers.push(super::wrappers::caller(
                            semantic,
                            function,
                            !called || site.uncertain,
                        ));
                    }
                    if potential && site.scope.is_none() {
                        if called {
                            initializer = Some(match initializer {
                                None => site.timing_uncertain,
                                Some(uncertain) => uncertain && site.timing_uncertain,
                            });
                        } else {
                            escaped_initializer = true;
                        }
                    }
                }
                if potential {
                    self.loader_calls
                        .entry(specifier.clone())
                        .or_default()
                        .push(LoaderCall {
                            name: if namespace {
                                member.clone().unwrap_or_else(|| name.clone())
                            } else {
                                name.clone()
                            },
                            member: if namespace { None } else { member },
                            callers,
                            initializer: initializer.is_some() || escaped_initializer,
                            timing_uncertain: initializer.unwrap_or(escaped_initializer),
                        });
                }
            }
        }
    }

    pub fn active(&self, position: (u32, u32), possible: bool) -> Vec<String> {
        let offset = position.0;
        let collection = self.suites.iter().any(|range| range.contains(&offset));
        let test = self.tests.iter().any(|range| range.contains(&offset));
        let hook = self.hooks.iter().find(|(range, _)| range.contains(&offset));
        self.registrations
            .iter()
            .filter(|m| {
                (possible || !m.uncertain)
                    && m.active(position, test, hook, collection, &self.suites)
            })
            .map(|m| m.name.clone())
            .collect()
    }

    // Only collection-time registrations can precede an arbitrary later call.
    pub fn deferred(&self) -> Vec<String> {
        self.active((u32::MAX, u32::MAX), false)
    }
}

impl Registration {
    fn active(
        &self,
        position: (u32, u32),
        test: bool,
        hook: Option<&(std::ops::Range<u32>, bool)>,
        collection: bool,
        suites: &[std::ops::Range<u32>],
    ) -> bool {
        let offset = position.0;
        // Bun drains describe callbacks after the test module, before hooks and tests.
        if self.collection {
            return test || hook.is_some() || (collection && position >= self.after);
        }
        if let Some((suite, each)) = &self.hook {
            if suite.contains(&offset) {
                if test {
                    return true;
                }
                if let Some((target, target_each)) = hook {
                    // All beforeAll hooks run before beforeEach. Within each phase,
                    // ancestors run first, then siblings in declaration order.
                    let nested = suites
                        .iter()
                        .any(|s| s.start > suite.start && s.contains(&offset));
                    if each != target_each {
                        return *target_each;
                    }
                    if nested || self.scope.as_ref().is_some_and(|s| s.start < target.start) {
                        return true;
                    }
                }
            }
        }
        match &self.scope {
            Some(range) => range.contains(&offset) && position >= self.after,
            None => test || hook.is_some() || collection || position >= self.after,
        }
    }
}
