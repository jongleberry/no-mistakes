use super::super::Collector;
use super::changes::{classify_write_effect, is_commonjs_escaped_member, WriteEffect};
use super::member_path::{is_transparent_wrapper, write_guard, MemberPath, WriteGuard};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;
use oxc_ast::AstKind;
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};

mod escape;
mod returns;
use returns::{find_exports_root, ExportsRoot};

pub(super) struct CommonJsWrite<'ast> {
    pub(super) span: Span,
    pub(super) effect: WriteEffect<'ast>,
}

fn is_replaced(guard: WriteGuard<'_>, w: Span, chosen: Span, last_ret: Option<u32>) -> bool {
    matches!(guard, WriteGuard::Unconditional)
        && w.end <= chosen.start
        && !last_ret.is_some_and(|ret| ret > w.start)
}

impl<'ast> Collector<'_, 'ast> {
    fn last_top_level_return(&self, chosen_start: u32) -> Option<u32> {
        let returns = self.read_constants.top_level_returns.get_or_init(|| {
            let mut out = Vec::new();
            returns::collect_module_returns(
                &self.bindings.program.body,
                &mut out,
                &self.read_constants,
            );
            out.sort_unstable();
            out
        });
        let idx = returns.partition_point(|&start| start <= chosen_start);
        idx.checked_sub(1).map(|i| returns[i])
    }

    /// Writes to `module.exports` besides `chosen_span`, skipping replaced top-level writes.
    pub(super) fn commonjs_export_writes(
        &self,
        chosen_span: Span,
        chosen_expr: &'ast Expression<'ast>,
        chosen_plain_primitive: bool,
    ) -> Vec<CommonJsWrite<'ast>> {
        let scope = self.bindings.semantic.scoping();
        let Some(refs) = scope.root_unresolved_references().get("module") else {
            return Vec::new();
        };
        let last_return = self.last_top_level_return(chosen_span.start);
        let (mut writes, mut saw_console) = (Vec::new(), None);
        for &ref_id in refs {
            let node_id = scope.get_reference(ref_id).node_id();
            if let Some(write) = self.commonjs_write(
                node_id,
                chosen_span,
                chosen_expr,
                chosen_plain_primitive,
                last_return,
                &mut saw_console,
            ) {
                writes.push(write);
            }
        }
        if let Some(span) = saw_console.filter(|_| !writes.is_empty()) {
            writes.push(CommonJsWrite {
                span,
                effect: WriteEffect::Opaque,
            });
        }
        writes
    }

    fn commonjs_write(
        &self,
        reference: NodeId,
        chosen_span: Span,
        chosen_expr: &'ast Expression<'ast>,
        chosen_plain_primitive: bool,
        last_return: Option<u32>,
        saw_console: &mut Option<Span>,
    ) -> Option<CommonJsWrite<'ast>> {
        let nodes = self.bindings.semantic.nodes();
        let in_fn = nodes.ancestor_kinds(reference).any(|k| {
            matches!(
                k,
                AstKind::Function(_)
                    | AstKind::ArrowFunctionExpression(_)
                    | AstKind::StaticBlock(_)
            )
        });
        let mut span = nodes.kind(reference).span();
        let mut parents = nodes.ancestor_kinds(reference).peekable();
        let exports_span = match find_exports_root(&mut parents, &mut span) {
            ExportsRoot::Found(found) => found,
            ExportsRoot::DirectWrite(write_span) => {
                if !in_fn
                    && is_replaced(
                        write_guard(parents, write_span),
                        write_span,
                        chosen_span,
                        last_return,
                    )
                {
                    return None;
                }
                return Some(CommonJsWrite {
                    span: write_span,
                    effect: WriteEffect::Opaque,
                });
            }
            ExportsRoot::Other => return None,
        };
        let is_arr = matches!(
            unwrap_ts_wrappers(chosen_expr),
            Expression::ArrayExpression(_)
        );
        let (mut span, mut path) = (exports_span, MemberPath::new());
        let (mut wrapped, mut in_container) = (false, false);
        while let Some(parent) = parents.next() {
            if is_transparent_wrapper(parent) || (!in_container && path.step(parent, span)) {
                span = parent.span();
                continue;
            }
            if is_commonjs_escaped_member(&path) {
                let gp = parents.peek().copied();
                if let Some(container) = self.value_wrapper_kind(parent, gp, span, is_arr) {
                    (wrapped, in_container, span) = (true, in_container | container, parent.span());
                    continue;
                }
            }
            let rest: Vec<_> = parents.collect();
            let ctx = escape::CommonJsCtx {
                span,
                path: &path,
                chosen_span,
                chosen_expr,
                chosen_plain_primitive,
                wrapped,
            };
            let target = self.classify_commonjs_parent(parent, &rest, ctx, saw_console)?;
            if in_fn {
                return Some(CommonJsWrite {
                    span: target.span,
                    effect: WriteEffect::Opaque,
                });
            }
            let guard = write_guard(rest.into_iter(), target.span);
            if is_replaced(guard, target.span, chosen_span, last_return) {
                return None;
            }
            let effect = if target.force_opaque {
                WriteEffect::Opaque
            } else {
                let plain = target.is_array || self.is_plain_write_target_expr(chosen_expr, &path);
                classify_write_effect(&path, target.is_first_arg, target.is_array, plain, guard)
            };
            return Some(CommonJsWrite {
                span: target.span,
                effect,
            });
        }
        None
    }
}
