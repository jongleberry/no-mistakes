use super::super::Collector;
use super::changes::{classify_write_effect, WriteEffect};
use super::member_path::{is_transparent_wrapper, write_guard, MemberPath, WriteGuard};
use oxc_ast::ast::Statement;
use oxc_ast::AstKind;
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::UnaryOperator;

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
    pub(super) fn commonjs_export_writes(&self, chosen_span: Span) -> Vec<CommonJsWrite<'ast>> {
        let scope = self.bindings.semantic.scoping();
        let Some(refs) = scope.root_unresolved_references().get("module") else {
            return Vec::new();
        };
        let last_return = self.last_top_level_return(chosen_span.start);
        let mut writes = Vec::new();
        for &ref_id in refs {
            let node_id = scope.get_reference(ref_id).node_id();
            if let Some(write) = self.commonjs_write(node_id, chosen_span, last_return) {
                writes.push(write);
            }
        }
        writes
    }

    fn commonjs_write(
        &self,
        reference: NodeId,
        chosen_span: Span,
        last_return: Option<u32>,
    ) -> Option<CommonJsWrite<'ast>> {
        let nodes = self.bindings.semantic.nodes();
        let mut span = nodes.kind(reference).span();
        let mut parents = nodes.ancestor_kinds(reference);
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
        let (mut span, mut path) = (exports_span, MemberPath::new());
        let (mut wrapped, mut in_container) = (false, false);
        for parent in parents.by_ref() {
            if is_transparent_wrapper(parent) {
                span = parent.span();
                continue;
            }
            if !in_container && path.step(parent, span) {
                span = parent.span();
                continue;
            }
            if super::changes::is_commonjs_escaped_member(&path) {
                if let Some(container) = self.value_wrapper_kind(parent, span) {
                    wrapped = true;
                    in_container |= container;
                    span = parent.span();
                    continue;
                }
            }
            let (write_span, is_first_arg, is_array) =
                self.write_span(parent, span, &path, chosen_span, wrapped)?;
            let guard = write_guard(parents, write_span);
            if is_replaced(guard, write_span, chosen_span, last_return) {
                return None;
            }
            let effect = classify_write_effect(&path, is_first_arg, is_array, guard);
            return Some(CommonJsWrite {
                span: write_span,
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
            if let AstKind::CallExpression(call) = parent {
                if self.mutates_first_arg(call, *span) {
                    return ExportsRoot::DirectWrite(call.span);
                }
            }
            return ExportsRoot::Other;
        }
        ExportsRoot::Other
    }

    fn write_span(
        &self,
        parent: AstKind<'ast>,
        span: Span,
        path: &MemberPath<'ast>,
        chosen_span: Span,
        wrapped: bool,
    ) -> Option<(Span, bool, bool)> {
        match parent {
            AstKind::AssignmentExpression(set) if set.left.span() == span => {
                (path.has_member() || set.span != chosen_span).then_some((set.span, wrapped, false))
            }
            AstKind::UpdateExpression(upd) if upd.argument.span() == span => {
                Some((upd.span, wrapped, false))
            }
            AstKind::UnaryExpression(unary) if unary.operator == UnaryOperator::Delete => {
                Some((unary.span, wrapped, false))
            }
            AstKind::CallExpression(call) if call.callee.span() == span => path
                .is_mutating_call()
                .then_some((call.span, wrapped, true)),
            AstKind::CallExpression(call) => self
                .mutating_call_arg(call, span, path, false, wrapped)
                .then_some((call.span, true, false)),
            AstKind::VariableDeclarator(decl)
                if decl.init.as_ref().is_some_and(|i| i.span() == span) =>
            {
                decl.id
                    .get_binding_identifiers()
                    .into_iter()
                    .filter_map(|id| id.symbol_id.get())
                    .any(|sym| self.is_symbol_changed(sym))
                    .then_some((decl.span, true, false))
            }
            _ => None,
        }
    }
}
