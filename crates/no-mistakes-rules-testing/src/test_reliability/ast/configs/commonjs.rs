use super::super::Collector;
use super::changes::{
    classify_write_effect, is_commonjs_escaped_member, is_readonly_condition_parent, WriteEffect,
};
use super::member_path::{is_transparent_wrapper, write_guard, MemberPath, WriteGuard};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, Statement};
use oxc_ast::AstKind;
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};

mod escape;

pub(super) struct CommonJsWrite<'ast> {
    pub(super) span: Span,
    pub(super) effect: WriteEffect<'ast>,
}

enum ExportsRoot {
    Found(Span),
    DirectWrite(Span),
    Other,
}

fn is_replaced(
    guard: WriteGuard<'_>,
    write_span: Span,
    chosen_span: Span,
    last_ret: Option<u32>,
) -> bool {
    matches!(guard, WriteGuard::Unconditional)
        && write_span.end <= chosen_span.start
        && !last_ret.is_some_and(|ret| ret > write_span.start)
}

fn is_exports_member(parent: AstKind<'_>, span: Span) -> bool {
    match parent {
        AstKind::StaticMemberExpression(read) => {
            read.object.span() == span && read.property.name == "exports"
        }
        AstKind::ComputedMemberExpression(read) => {
            read.object.span() == span
                && read
                    .static_property_name()
                    .is_none_or(|name| name == "exports")
        }
        _ => false,
    }
}

impl<'ast> Collector<'_, 'ast> {
    fn last_top_level_return(&self, chosen_start: u32) -> Option<u32> {
        let returns = self.read_constants.top_level_returns.get_or_init(|| {
            self.bindings
                .program
                .body
                .iter()
                .filter_map(|stmt| {
                    self.read_constants.record_return_scan();
                    matches!(stmt, Statement::ReturnStatement(_)).then(|| stmt.span().start)
                })
                .collect()
        });
        let idx = returns.partition_point(|&start| start <= chosen_start);
        idx.checked_sub(1).map(|i| returns[i])
    }

    /// Writes to `module.exports` besides the chosen assignment at `chosen_span`.
    /// Direct top-level writes before `chosen_span` with no intervening top-level
    /// `return` are ignored because `chosen_span` replaces `module.exports`.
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
        let mut span = nodes.kind(reference).span();
        let mut parents = nodes.ancestor_kinds(reference).peekable();
        let exports_span = match self.find_exports_root(&mut parents, &mut span) {
            ExportsRoot::Found(found) => found,
            ExportsRoot::DirectWrite(write_span) => {
                let guard = write_guard(parents, write_span);
                return (!is_replaced(guard, write_span, chosen_span, last_return)).then_some(
                    CommonJsWrite {
                        span: write_span,
                        effect: WriteEffect::Opaque,
                    },
                );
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
            let guard = write_guard(rest.into_iter(), target.span);
            if is_replaced(guard, target.span, chosen_span, last_return) {
                return None;
            }
            let effect = if target.force_opaque {
                WriteEffect::Opaque
            } else {
                classify_write_effect(&path, target.is_first_arg, target.is_array, guard)
            };
            return Some(CommonJsWrite {
                span: target.span,
                effect,
            });
        }
        None
    }

    fn find_exports_root(
        &self,
        parents: &mut impl Iterator<Item = AstKind<'ast>>,
        span: &mut Span,
    ) -> ExportsRoot {
        for parent in parents {
            if is_transparent_wrapper(parent) {
                *span = parent.span();
                continue;
            }
            if is_exports_member(parent, *span) {
                return ExportsRoot::Found(parent.span());
            }
            if matches!(
                parent,
                AstKind::StaticMemberExpression(m)
                    if m.object.span() == *span && m.property.name != "exports"
            ) || is_readonly_condition_parent(parent, *span)
            {
                return ExportsRoot::Other;
            }
            return ExportsRoot::DirectWrite(parent.span());
        }
        ExportsRoot::Other
    }
}
