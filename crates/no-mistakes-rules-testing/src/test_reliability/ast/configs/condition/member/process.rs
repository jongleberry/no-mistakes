use super::super::super::super::Collector;
use super::super::super::changes::{call_arg_position, is_readonly_condition_parent};
use super::super::super::member_path::{is_transparent_wrapper, MemberPath};
use no_mistakes_ts_facts::ast::{js_literal, property_key_name};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression};
use oxc_ast::AstKind;
use oxc_semantic::NodeId;
use oxc_span::GetSpan;
use oxc_syntax::operator::UnaryOperator;

const GLOBAL_PROCESS_ROOTS: [&str; 4] = ["globalThis", "global", "self", "window"];
const SAFE_ENV_ROOT_MEMBERS: &[&str] = &[
    "arch", "argv", "cwd", "dirname", "execArgv", "execPath", "exitCode", "filename", "main",
    "pid", "platform", "ppid", "resolve", "stderr", "stdin", "stdout", "title", "url", "version",
    "versions",
];

fn is_process_module(specifier: &str) -> bool {
    matches!(
        specifier,
        "process" | "node:process" | "module" | "node:module"
    )
}

fn may_load_process_module(expr: &Expression<'_>) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::StringLiteral(lit) => is_process_module(&js_literal(lit)),
        _ => true,
    }
}

impl Collector<'_, '_> {
    pub(super) fn has_process_write(&self) -> bool {
        *self.read_constants.process_mutated.get_or_init(|| {
            self.bindings
                .other_imports()
                .values()
                .any(|imp| is_process_module(imp.specifier.as_ref()))
                || self.has_dynamic_process_import()
                || self.any_unresolved("process", |id| self.is_env_root_mutated(id))
                || GLOBAL_PROCESS_ROOTS.into_iter().any(|name| {
                    self.any_unresolved(name, |id| {
                        self.touches_global_except(id, |p| {
                            p != "process" && !GLOBAL_PROCESS_ROOTS.contains(&p)
                        })
                    })
                })
                || self.any_unresolved("module", |id| {
                    self.touches_global_except(id, |p| {
                        matches!(p, "exports" | "id" | "filename" | "path" | "loaded")
                    })
                })
                || self.any_unresolved("eval", |_| true)
                || self.any_unresolved("require", |id| self.is_process_require(id))
        })
    }

    fn has_dynamic_process_import(&self) -> bool {
        self.bindings.semantic.nodes().iter().any(|node| {
            matches!(
                node.kind(),
                AstKind::ImportExpression(imp) if may_load_process_module(&imp.source)
            )
        })
    }

    fn any_unresolved(&self, name: &str, mut check: impl FnMut(NodeId) -> bool) -> bool {
        let scope = self.bindings.semantic.scoping();
        scope
            .root_unresolved_references()
            .get(name)
            .is_some_and(|refs| {
                refs.iter()
                    .any(|&ref_id| check(scope.get_reference(ref_id).node_id()))
            })
    }

    fn touches_global_except(&self, node_id: NodeId, is_safe: impl Fn(&str) -> bool) -> bool {
        let nodes = self.bindings.semantic.nodes();
        let mut span = nodes.kind(node_id).span();
        let mut path = MemberPath::new();
        for parent in nodes.ancestor_kinds(node_id) {
            if is_transparent_wrapper(parent) || path.step(parent, span) {
                span = parent.span();
                continue;
            }
            return !(path.has_member() && path.first_property().is_some_and(is_safe));
        }
        true
    }

    fn is_process_require(&self, node_id: NodeId) -> bool {
        let nodes = self.bindings.semantic.nodes();
        let mut span = nodes.kind(node_id).span();
        for parent in nodes.ancestor_kinds(node_id) {
            if is_transparent_wrapper(parent) {
                span = parent.span();
                continue;
            }
            return match parent {
                AstKind::CallExpression(call) if call.callee.span() == span => call
                    .arguments
                    .first()
                    .and_then(|arg| arg.as_expression())
                    .is_none_or(may_load_process_module),
                AstKind::StaticMemberExpression(m)
                    if m.object.span() == span && m.property.name == "resolve" =>
                {
                    false
                }
                _ => true,
            };
        }
        false
    }

    pub(super) fn has_import_meta_write(&self) -> bool {
        *self
            .read_constants
            .fn_cache
            .import_meta_mutated
            .get_or_init(|| {
                self.bindings.semantic.nodes().iter().any(|node| {
                    matches!(node.kind(), AstKind::ImportMeta(_))
                        && self.is_env_root_mutated(node.id())
                })
            })
    }

    fn is_env_root_mutated(&self, node_id: NodeId) -> bool {
        let nodes = self.bindings.semantic.nodes();
        let mut span = nodes.kind(node_id).span();
        let mut path = MemberPath::new();
        for parent in nodes.ancestor_kinds(node_id) {
            if is_transparent_wrapper(parent) || path.step(parent, span) {
                span = parent.span();
                continue;
            }
            if path.has_member() {
                match path.first_property() {
                    Some("env") => {}
                    Some(p) if SAFE_ENV_ROOT_MEMBERS.contains(&p) => return false,
                    _ => return true,
                }
            }
            if path.depth() <= 1 {
                return !match parent {
                    AstKind::VariableDeclarator(decl)
                        if decl.init.as_ref().is_some_and(|i| i.span() == span) =>
                    {
                        match &decl.id {
                            BindingPattern::ObjectPattern(_) if path.depth() == 1 => true,
                            BindingPattern::ObjectPattern(pat)
                                if pat.rest.is_some()
                                    || pat.properties.iter().any(|prop| {
                                        !property_key_name(&prop.key).is_some_and(|k| {
                                            k == "env"
                                                || SAFE_ENV_ROOT_MEMBERS.contains(&k.as_ref())
                                        })
                                    }) =>
                            {
                                false
                            }
                            BindingPattern::BindingIdentifier(_)
                            | BindingPattern::ObjectPattern(_) => !decl
                                .id
                                .get_binding_identifiers()
                                .into_iter()
                                .filter_map(|id| id.symbol_id.get())
                                .any(|sym| self.is_symbol_changed(sym)),
                            _ => false,
                        }
                    }
                    AstKind::CallExpression(call) => {
                        call_arg_position(&call.arguments, span).is_some()
                            && self.is_readonly_call(call, false)
                    }
                    AstKind::ExpressionStatement(_) => true,
                    _ => is_readonly_condition_parent(parent, span),
                };
            }
            return match parent {
                AstKind::AssignmentExpression(set) if set.left.span() == span => true,
                AstKind::AssignmentTargetPropertyProperty(p) if p.binding.span() == span => true,
                AstKind::AssignmentTargetWithDefault(d) if d.binding.span() == span => true,
                AstKind::AssignmentTargetRest(_)
                | AstKind::ArrayAssignmentTarget(_)
                | AstKind::ObjectAssignmentTarget(_) => true,
                AstKind::ForInStatement(s) if s.left.span() == span => true,
                AstKind::ForOfStatement(s) if s.left.span() == span => true,
                AstKind::UpdateExpression(_) => true,
                AstKind::UnaryExpression(u) => u.operator == UnaryOperator::Delete,
                AstKind::CallExpression(call) if self.mutates_first_arg(call, span) => true,
                _ => false,
            };
        }
        false
    }
}
