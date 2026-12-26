use super::super::Collector;
use super::changes::{classify_write_effect, WriteEffect};
use super::member_path::{is_transparent_wrapper, MemberPath};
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

enum TopLevelWrite {
    Replaced,
    Unconditional,
    Conditional,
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

fn classify_top_level_write<'a>(
    mut parents: impl Iterator<Item = AstKind<'a>>,
    write_span: Span,
    chosen_span: Span,
    last_return: Option<u32>,
) -> TopLevelWrite {
    let Some(first) = parents.find(|kind| !is_transparent_wrapper(*kind)) else {
        return TopLevelWrite::Conditional;
    };
    if !matches!(first, AstKind::ExpressionStatement(_))
        || !matches!(parents.next(), Some(AstKind::Program(_)))
        || parents.next().is_some()
    {
        return TopLevelWrite::Conditional;
    }
    if write_span.end <= chosen_span.start {
        return if last_return.is_some_and(|ret| ret > write_span.start) {
            TopLevelWrite::Conditional
        } else {
            TopLevelWrite::Replaced
        };
    }
    TopLevelWrite::Unconditional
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
                return (!matches!(
                    classify_top_level_write(parents, write_span, chosen_span, last_return),
                    TopLevelWrite::Replaced
                ))
                .then_some(CommonJsWrite {
                    span: write_span,
                    effect: WriteEffect::Opaque,
                });
            }
            ExportsRoot::Other => return None,
        };
        let (mut span, mut path) = (exports_span, MemberPath::new());
        for parent in parents.by_ref() {
            if is_transparent_wrapper(parent) || path.step(parent, span) {
                span = parent.span();
                continue;
            }
            let (write_span, is_first_arg, is_array) =
                self.write_span(parent, span, &path, chosen_span)?;
            let unconditional =
                match classify_top_level_write(parents, write_span, chosen_span, last_return) {
                    TopLevelWrite::Replaced => return None,
                    TopLevelWrite::Unconditional => true,
                    TopLevelWrite::Conditional => false,
                };
            let effect = classify_write_effect(&path, is_first_arg, is_array, unconditional);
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
    ) -> Option<(Span, bool, bool)> {
        match parent {
            AstKind::AssignmentExpression(set) if set.left.span() == span => {
                (path.has_member() || set.span != chosen_span).then_some((set.span, false, false))
            }
            AstKind::UpdateExpression(upd) if upd.argument.span() == span => {
                Some((upd.span, false, false))
            }
            AstKind::UnaryExpression(unary) if unary.operator == UnaryOperator::Delete => {
                Some((unary.span, false, false))
            }
            AstKind::CallExpression(call) if call.callee.span() == span => {
                path.is_mutating_call().then_some((call.span, false, true))
            }
            AstKind::CallExpression(call) => self
                .mutates_first_arg(call, span)
                .then_some((call.span, true, false)),
            _ => None,
        }
    }
}
