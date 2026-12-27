use super::super::super::super::bindings::Runner;
use super::super::super::super::Collector;
use super::super::super::member_path::is_transparent_wrapper;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{AssignmentTarget, BindingPattern, Expression};
use oxc_ast::AstKind;
use oxc_semantic::NodeId;
use oxc_span::GetSpan;

impl Collector<'_, '_> {
    pub(in super::super) fn is_external_callback_param(&self, decl_id: NodeId) -> bool {
        let nodes = self.bindings.semantic.nodes();
        let scope = self.bindings.semantic.scoping();
        let Some(fn_id) = nodes.ancestor_ids(decl_id).find(|&id| {
            matches!(
                nodes.kind(id),
                AstKind::ArrowFunctionExpression(_) | AstKind::Function(_)
            )
        }) else {
            return false;
        };
        self.read_constants
            .fn_cache
            .cached_external_callback_fn(fn_id, || {
                if self.is_external_fn_usage(fn_id) {
                    return true;
                }
                let fn_sym = match nodes.kind(fn_id) {
                    AstKind::Function(func) => func.id.as_ref().and_then(|id| id.symbol_id.get()),
                    _ => {
                        let mut span = nodes.kind(fn_id).span();
                        let mut found = None;
                        for parent_id in nodes.ancestor_ids(fn_id) {
                            let parent = nodes.kind(parent_id);
                            if is_transparent_wrapper(parent) {
                                span = parent.span();
                                continue;
                            }
                            if let AstKind::VariableDeclarator(decl) = parent {
                                if decl.init.as_ref().is_some_and(|i| i.span() == span) {
                                    if matches!(
                                        nodes.parent_kind(nodes.parent_id(parent_id)),
                                        AstKind::ExportNamedDeclaration(_)
                                    ) {
                                        return true;
                                    }
                                    if let BindingPattern::BindingIdentifier(id) = &decl.id {
                                        found = id.symbol_id.get();
                                    }
                                }
                            }
                            break;
                        }
                        found
                    }
                };
                fn_sym.is_some_and(|sym| {
                    scope.get_resolved_references(sym).any(|r| {
                        self.read_constants.fn_cache.record_external_fn_ref_visit();
                        !r.is_write() && self.is_external_fn_usage(r.node_id())
                    })
                })
            })
    }

    fn is_external_fn_usage(&self, node_id: NodeId) -> bool {
        let nodes = self.bindings.semantic.nodes();
        let mut span = nodes.kind(node_id).span();
        for parent in nodes.ancestor_kinds(node_id) {
            if is_transparent_wrapper(parent) {
                span = parent.span();
                continue;
            }
            return match parent {
                AstKind::ExportDefaultDeclaration(_)
                | AstKind::ExportNamedDeclaration(_)
                | AstKind::ExportSpecifier(_)
                | AstKind::TSExportAssignment(_) => true,
                AstKind::AssignmentExpression(assign) if assign.right.span() == span => {
                    let AssignmentTarget::StaticMemberExpression(m) = &assign.left else {
                        return false;
                    };
                    m.property.name == "exports"
                        && matches!(
                            unwrap_ts_wrappers(&m.object),
                            Expression::Identifier(id)
                                if id.name == "module" && self.bindings.symbol(id).is_none()
                        )
                }
                AstKind::CallExpression(call) if call.callee.span() != span => {
                    self.merged_arguments(call, Runner::Vitest).is_some()
                        || self.merged_arguments(call, Runner::Playwright).is_some()
                }
                _ => false,
            };
        }
        false
    }
}
