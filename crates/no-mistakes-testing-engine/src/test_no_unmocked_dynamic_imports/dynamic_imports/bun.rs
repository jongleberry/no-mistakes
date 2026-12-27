use super::string_arg;
use oxc_ast::{ast::CallExpression, AstKind};
use oxc_semantic::Semantic;
use oxc_span::GetSpan;
use std::ops::Range;

#[derive(Clone, Default)]
pub struct Bun {
    pub imported: bool,
    pub unread: Vec<usize>,
    pub registrations: Vec<Registration>,
    hooks: Vec<Range<u32>>,
    tests: Vec<Range<u32>>,
}

#[derive(Clone)]
pub struct Registration {
    pub name: String,
    after: u32,
    scope: Option<Range<u32>>,
    hook: bool,
}

impl Bun {
    // Registration order within a callback matters even for calls on the same line.
    // Test callbacks run after module initialization and beforeEach.
    pub fn active(&self, offset: u32) -> Vec<String> {
        let test = self.tests.iter().any(|range| range.contains(&offset));
        self.registrations
            .iter()
            .filter(|m| {
                if m.hook && test {
                    return true;
                }
                match &m.scope {
                    Some(range) => range.contains(&offset) && offset >= m.after,
                    None => test || offset >= m.after,
                }
            })
            .map(|m| m.name.clone())
            .collect()
    }

    // The dependency graph identifies a test file, not individual callback invocations.
    // Only a sole test can supply a callback-local mock for the whole file.
    pub fn deferred(&self) -> Vec<String> {
        self.registrations
            .iter()
            .filter(|m| {
                m.scope.is_none()
                    || m.hook
                    || (self.tests.len() == 1 && m.scope == self.tests.first().cloned())
            })
            .map(|m| m.name.clone())
            .collect()
    }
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
    for m in &mut bun.registrations {
        m.hook = m.scope.as_ref().is_some_and(|s| bun.hooks.contains(s));
    }
    bun
}

impl Bun {
    fn record_callbacks(
        &mut self,
        semantic: &Semantic<'_>,
        name: &str,
        parent: oxc_semantic::NodeId,
        receiver: oxc_semantic::NodeId,
    ) {
        let nodes = semantic.nodes();
        if !matches!(name, "test" | "it" | "beforeEach") {
            return;
        }
        let AstKind::CallExpression(call) = nodes.kind(parent) else {
            return;
        };
        if call.callee.span().start != nodes.get_node(receiver).span().start {
            return;
        }
        let mut outer = call;
        if let AstKind::CallExpression(next) = nodes.parent_kind(parent) {
            if next.callee.span().start == call.span.start {
                outer = next;
            }
        }
        for arg in &outer.arguments {
            if matches!(
                arg,
                oxc_ast::ast::Argument::ArrowFunctionExpression(_)
                    | oxc_ast::ast::Argument::FunctionExpression(_)
            ) {
                let span = arg.span();
                if name == "beforeEach" {
                    self.hooks.push(span.start..span.end);
                } else {
                    self.tests.push(span.start..span.end);
                }
            }
        }
    }

    fn register(&mut self, source: &str, semantic: &Semantic<'_>, call: &CallExpression<'_>) {
        let scope = semantic
            .nodes()
            .ancestor_kinds(call.node_id.get())
            .find_map(|node| match node {
                AstKind::Function(f) => Some(f.span.start..f.span.end),
                AstKind::ArrowFunctionExpression(f) => Some(f.span.start..f.span.end),
                _ => None,
            });
        if let Some(name) = call
            .arguments
            .first()
            .and_then(string_arg)
            .filter(|_| call.arguments.len() >= 2)
        {
            self.registrations.push(Registration {
                name,
                after: call.span.end,
                scope,
                hook: false,
            });
        } else {
            self.unread
                .push(no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line(
                    source,
                    call.span.start as usize,
                ) as usize);
        }
    }
}
