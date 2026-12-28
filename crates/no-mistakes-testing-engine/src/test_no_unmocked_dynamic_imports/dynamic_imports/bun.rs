mod execution;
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
    pub isolated_exports: std::collections::BTreeMap<u32, String>,
    pub discarded: std::collections::HashSet<String>,
    pub unread: Vec<usize>,
    pub registrations: Vec<Registration>,
    pub uses: std::collections::BTreeMap<String, Vec<(u32, u32)>>,
    pub loader_calls: std::collections::BTreeMap<String, Vec<LoaderCall>>,
    pub direct: std::collections::BTreeMap<u32, Vec<(u32, u32)>>,
    pub(super) eager: std::collections::HashSet<u32>,
    suites: Vec<Range<u32>>,
    hooks: Vec<(Range<u32>, bool)>,
    tests: Vec<Range<u32>>,
}

#[derive(Clone)]
pub struct Registration {
    pub name: String,
    collection: bool,
    uncertain: bool,
    after: (u32, u32),
    scope: Option<Range<u32>>,
    hook: Option<(Range<u32>, bool)>,
}

#[derive(Clone)]
pub struct LoaderCall {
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
    fn record_callbacks(
        &mut self,
        semantic: &Semantic<'_>,
        name: &str,
        parent: oxc_semantic::NodeId,
        receiver: oxc_semantic::NodeId,
    ) {
        let nodes = semantic.nodes();
        if !matches!(
            name,
            "test" | "it" | "beforeEach" | "beforeAll" | "describe"
        ) {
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
                if name == "describe" {
                    self.suites.push(span.start..span.end);
                } else if matches!(name, "beforeEach" | "beforeAll") {
                    self.hooks
                        .push((span.start..span.end, name == "beforeEach"));
                } else {
                    self.tests.push(span.start..span.end);
                }
            }
        }
    }

    fn register(&mut self, source: &str, semantic: &Semantic<'_>, call: &CallExpression<'_>) {
        if let Some(name) = call
            .arguments
            .first()
            .and_then(string_arg)
            .filter(|_| call.arguments.len() >= 2)
        {
            for site in execution::sites(semantic, call.node_id.get(), call.span.end) {
                self.registrations.push(Registration {
                    name: name.clone(),
                    after: (site.offset, call.span.end),
                    scope: site.scope,
                    collection: false,
                    uncertain: site.uncertain,
                    hook: None,
                });
            }
        } else {
            self.unread
                .push(no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line(
                    source,
                    call.span.start as usize,
                ) as usize);
        }
    }
}
