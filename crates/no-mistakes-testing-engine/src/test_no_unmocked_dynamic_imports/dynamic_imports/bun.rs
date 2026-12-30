mod callbacks;
mod execution;
mod factory;
mod loads;
mod references;
mod scope;
mod wrappers;
use super::string_arg;
use oxc_ast::{ast::CallExpression, AstKind};
use oxc_semantic::Semantic;
use oxc_span::GetSpan;
use std::ops::Range;

#[derive(Clone, Default)]
pub struct Bun {
    pub imported: bool,
    pub loads: Vec<(String, Vec<u32>, bool)>,
    pub isolated_exports: std::collections::BTreeMap<u32, String>,
    pub discarded: std::collections::HashSet<String>,
    pub unread: Vec<usize>,
    pub registrations: Vec<Registration>,
    pub factories: Vec<factory::Factory>,
    pub loader_calls: std::collections::BTreeMap<String, Vec<LoaderCall>>,
    pub direct: std::collections::BTreeMap<u32, Vec<Vec<u32>>>,
    pub(super) eager: std::collections::HashSet<u32>,
    suites: Vec<Range<u32>>,
    hooks: Vec<callbacks::Hook>,
    uncertain_suites: Vec<Range<u32>>,
    tests: Vec<(Range<u32>, u32)>,
}

#[derive(Clone)]
pub struct Registration {
    factory: usize,
    pub name: Option<String>,
    collection: bool,
    uncertain: bool,
    after: Vec<u32>,
    expanded: bool,
    scope: Option<Range<u32>>,
    hook: Option<(Range<u32>, bool, Vec<u32>)>,
}

#[derive(Clone)]
pub struct LoaderCall {
    pub positions: Vec<Vec<u32>>,
    pub name: String,
    pub member: Option<String>,
    pub callers: Vec<wrappers::Caller>,
    pub initializer: bool,
    pub timing_uncertain: bool,
}

pub(super) fn collect(source: &str, semantic: &Semantic<'_>) -> Bun {
    let mut bun = Bun::default();
    let nodes = semantic.nodes();
    let scopes = semantic.scoping();
    for id in scopes.symbol_ids() {
        let decl = scopes.symbol_declaration(id);
        let AstKind::ImportDeclaration(import) = nodes.parent_kind(decl) else {
            continue;
        };
        if import.import_kind.is_type() || import.source.value != "bun:test" {
            continue;
        }
        bun.imported = true;
        let export = match nodes.kind(decl) {
            AstKind::ImportSpecifier(s) if !s.import_kind.is_type() => {
                Some(s.imported.name().to_string())
            }
            AstKind::ImportNamespaceSpecifier(_) => None,
            _ => continue,
        };
        for reference in scopes.get_resolved_references(id) {
            let mut parents = nodes.ancestors(reference.node_id());
            let Some(mut parent) = parents.next() else {
                continue;
            };
            let name = if let Some(name) = &export {
                name.as_str()
            } else {
                let AstKind::StaticMemberExpression(member) = parent.kind() else {
                    continue;
                };
                let Some(next) = parents.next() else { continue };
                parent = next;
                member.property.name.as_str()
            };
            if let AstKind::StaticMemberExpression(member) = parent.kind() {
                if name == "mock" && member.property.name == "module" {
                    if let Some(AstKind::CallExpression(call)) = parents.next().map(|n| n.kind()) {
                        if call.callee.span().start == member.span.start {
                            bun.register(source, semantic, call);
                        }
                    }
                    continue;
                }
                let Some(next) = parents.next() else { continue };
                parent = next;
            }
            bun.record_callbacks(semantic, name, parent.id(), reference.node_id());
        }
    }
    bun.classify(semantic);
    bun
}

impl Bun {
    fn register(&mut self, source: &str, semantic: &Semantic<'_>, call: &CallExpression<'_>) {
        let name = call
            .arguments
            .first()
            .and_then(string_arg)
            .filter(|_| call.arguments.len() >= 2);
        if name.is_none() {
            self.unread
                .push(no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line(
                    source,
                    call.span.start as usize,
                ) as usize);
            if call.arguments.len() < 2 {
                return;
            }
        }
        let factory = self.factories.len();
        self.factories.push(factory::inspect(call, name.clone()));
        for site in execution::sites(semantic, call.node_id.get(), call.span.end) {
            self.registrations.push(Registration {
                factory,
                name: name.clone(),
                after: site.position,
                expanded: site.expanded,
                scope: site.scope,
                collection: false,
                uncertain: site.uncertain,
                hook: None,
            });
        }
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Phase {
    Module,
    Collection,
    BeforeAll,
    BeforeEach,
    Test,
}

impl Registration {
    fn phase(&self) -> Phase {
        match &self.hook {
            Some((_, true, _)) => Phase::BeforeEach,
            Some(_) => Phase::BeforeAll,
            None if self.collection => Phase::Collection,
            None if self.scope.is_none() => Phase::Module,
            None => Phase::Test,
        }
    }

    /// Compare execution paths only within one callback placement. Source
    /// offsets in distinct hooks or suites cannot establish execution order.
    pub fn certainly_follows(&self, earlier: &Self) -> bool {
        !self.uncertain
            && (self.phase() > earlier.phase()
                || (self.scope == earlier.scope
                    && self.hook == earlier.hook
                    && self.after > earlier.after))
    }
}

#[cfg(test)]
mod tests;
