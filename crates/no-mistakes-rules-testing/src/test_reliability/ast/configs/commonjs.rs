use super::super::Collector;
use super::member_path::{is_transparent_wrapper, MemberPath};
use oxc_ast::ast::{CallExpression, Statement};
use oxc_ast::AstKind;
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::UnaryOperator;

pub(super) struct CommonJsWrite<'ast> {
    pub(super) span: Span,
    pub(super) invalidates: Option<&'ast str>,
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
) -> TopLevelWrite {
    let Some(first) = parents.find(|kind| !is_transparent_wrapper(*kind)) else {
        return TopLevelWrite::Conditional;
    };
    if !matches!(first, AstKind::ExpressionStatement(_)) {
        return TopLevelWrite::Conditional;
    }
    let Some(AstKind::Program(program)) = parents.next() else {
        return TopLevelWrite::Conditional;
    };
    if parents.next().is_some() {
        return TopLevelWrite::Conditional;
    }
    if write_span.end <= chosen_span.start {
        let has_return = program.body.iter().any(|stmt| {
            let span = stmt.span();
            span.start > write_span.start
                && span.start <= chosen_span.start
                && matches!(stmt, Statement::ReturnStatement(_))
        });
        return if has_return {
            TopLevelWrite::Conditional
        } else {
            TopLevelWrite::Replaced
        };
    }
    TopLevelWrite::Unconditional
}

impl<'ast> Collector<'_, 'ast> {
    /// Writes to `module.exports` besides the chosen top-level `module.exports = ...`
    /// assignment. Detects assignments, updates (`++`/`--`), `delete`,
    /// `Object.assign` targeting `module`, `module.exports`, or a property of it,
    /// and mutating array methods (`push`, `unshift`, `splice`, `pop`, `shift`,
    /// `sort`, `reverse`, `fill`, `copyWithin`). Other forms such as
    /// `Object.defineProperty` are not detected. Direct top-level writes strictly
    /// before `chosen_span` with no intervening top-level `return` are ignored
    /// because `chosen_span` replaces `module.exports`. Only unconditional direct
    /// property overwrites/deletes after `chosen_span` set `invalidates`.
    pub(super) fn commonjs_export_writes(&self, chosen_span: Span) -> Vec<CommonJsWrite<'ast>> {
        let scope = self.bindings.semantic.scoping();
        let Some(refs) = scope.root_unresolved_references().get("module") else {
            return Vec::new();
        };
        let mut writes = Vec::new();
        for &ref_id in refs {
            let node_id = scope.get_reference(ref_id).node_id();
            if let Some(write) = self.commonjs_write(node_id, chosen_span) {
                writes.push(write);
            }
        }
        writes
    }

    fn commonjs_write(&self, reference: NodeId, chosen_span: Span) -> Option<CommonJsWrite<'ast>> {
        let nodes = self.bindings.semantic.nodes();
        let mut span = nodes.kind(reference).span();
        let mut parents = nodes.ancestor_kinds(reference);
        let exports_span = match self.find_exports_root(&mut parents, &mut span) {
            ExportsRoot::Found(found) => found,
            ExportsRoot::DirectWrite(write_span) => {
                return (!matches!(
                    classify_top_level_write(parents, write_span, chosen_span),
                    TopLevelWrite::Replaced
                ))
                .then_some(CommonJsWrite {
                    span: write_span,
                    invalidates: None,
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
            let (write_span, direct_prop) = self.write_span(parent, span, &path, chosen_span)?;
            let invalidates = match classify_top_level_write(parents, write_span, chosen_span) {
                TopLevelWrite::Replaced => return None,
                TopLevelWrite::Unconditional => direct_prop,
                TopLevelWrite::Conditional => None,
            };
            return Some(CommonJsWrite {
                span: write_span,
                invalidates,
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
                if self.assigns_to(call, *span) {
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
    ) -> Option<(Span, Option<&'ast str>)> {
        match parent {
            AstKind::AssignmentExpression(set) if set.left.span() == span => (path.has_member()
                || set.span != chosen_span)
                .then_some((set.span, path.direct_property())),
            AstKind::UpdateExpression(upd) if upd.argument.span() == span => {
                Some((upd.span, path.direct_property()))
            }
            AstKind::UnaryExpression(unary) if unary.operator == UnaryOperator::Delete => {
                Some((unary.span, path.direct_property()))
            }
            AstKind::CallExpression(call) => self.call_write_span(call, span, path),
            _ => None,
        }
    }

    fn call_write_span(
        &self,
        call: &CallExpression<'ast>,
        span: Span,
        path: &MemberPath<'ast>,
    ) -> Option<(Span, Option<&'ast str>)> {
        if call.callee.span() == span {
            return path.is_mutating_call().then_some((call.span, None));
        }
        self.assigns_to(call, span).then_some((call.span, None))
    }
}
