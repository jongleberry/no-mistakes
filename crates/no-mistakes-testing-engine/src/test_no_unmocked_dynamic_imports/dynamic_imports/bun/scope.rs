use super::{
    execution::sites,
    references::{call_reference, escape_reference},
    Bun, LoaderCall,
};
use oxc_ast::AstKind;
use oxc_semantic::Semantic;
use oxc_span::GetSpan;
use std::collections::HashSet;

impl Bun {
    pub(super) fn classify(&mut self, semantic: &Semantic<'_>) {
        self.classify_callbacks();
        let nodes = semantic.nodes();
        let scopes = semantic.scoping();
        for node in nodes.iter() {
            if let AstKind::ImportExpression(import) = node.kind() {
                if let Some(name) = super::references::isolated_export(semantic, node.id()) {
                    self.isolated_exports.insert(import.span.start, name);
                }
                let starts: Vec<_> = sites(semantic, node.id(), import.span.start)
                    .into_iter()
                    .filter(|s| !s.expanded)
                    .collect();
                if starts.iter().any(|s| s.scope.is_none()) {
                    self.eager.insert(import.span.start);
                }
                if !self.registrations.is_empty() && !starts.is_empty() {
                    self.direct.insert(
                        import.span.start,
                        starts.into_iter().map(|s| s.position).collect(),
                    );
                }
            }
        }
        let record_uses = self.imported;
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
                let mut positions = Vec::new();
                let potential =
                    called || escape_reference(semantic, reference.node_id(), namespace);
                let mut initializer = None;
                let mut escaped_initializer = false;
                for site in sites(semantic, reference.node_id(), start) {
                    if record_uses && potential && !site.expanded {
                        positions.push(site.position);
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
                                None => site.uncertain,
                                Some(uncertain) => uncertain && site.uncertain,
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
                            positions,
                            callers,
                            initializer: initializer.is_some() || escaped_initializer,
                            timing_uncertain: initializer.unwrap_or(escaped_initializer),
                        });
                }
            }
        }
    }

    // A shared callback can run in several phases. Resolve aliases before
    // intersecting, since different specifiers can cover the same target.
    pub fn covered<T: Eq + std::hash::Hash>(
        &self,
        position: &[u32],
        possible: bool,
        resolve: impl Fn(&[String]) -> HashSet<T>,
    ) -> Option<HashSet<T>> {
        let placements = self.hooks.iter().filter(|h| h.body.contains(&position[0]));
        // Optional placements can be skipped on the optimistic path. If
        // all are optional, at least one must actually admit the mock.
        let required = placements.clone().any(|h| !h.uncertain);
        let mut hooks = placements.filter(|h| !possible || !required || !h.uncertain);
        // None allows any possible target. A concrete earlier use still
        // constrains the intersection even when another hook is unreadable.
        let targets = |hook| {
            let at = |test| {
                let names = self.active(position, possible, hook, test);
                if possible && names.iter().any(Option::is_none) {
                    None
                } else {
                    Some(resolve(&names.into_iter().flatten().collect::<Vec<_>>()))
                }
            };
            // Different suites can supply different registrations of the same target.
            let mut sites = self
                .tests
                .iter()
                .filter_map(|(range, site)| range.contains(&position[0]).then_some(*site));
            std::iter::once(at(sites.next()))
                .chain(sites.map(|site| at(Some(site))))
                .flatten()
                .reduce(|mut common, current| {
                    common.retain(|target| current.contains(target));
                    common
                })
        };
        let mut common = targets(hooks.next());
        for hook in hooks {
            let current = targets(Some(hook));
            if possible && !required {
                common.as_mut()?.extend(current?);
            } else if let Some(mut current) = current {
                if let Some(prior) = &common {
                    current.retain(|target| prior.contains(target));
                }
                common = Some(current);
            }
        }
        common
    }

    fn active(
        &self,
        position: &[u32],
        possible: bool,
        hook: Option<&super::callbacks::Hook>,
        test: Option<u32>,
    ) -> Vec<Option<String>> {
        let offset = position[0];
        let collection = self.suites.iter().any(|range| range.contains(&offset));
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
        self.deferred_names(false)
    }

    pub fn deferred_names(&self, possible: bool) -> Vec<String> {
        self.active(&[u32::MAX], possible, None, None)
            .into_iter()
            .flatten()
            .collect()
    }
}
