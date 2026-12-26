use super::super::Collector;
use super::changes::{is_transparent_wrapper, MemberPath};
use oxc_ast::ast::{CallExpression, Statement};
use oxc_ast::AstKind;
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::UnaryOperator;

pub(super) struct CommonJsWrite<'ast> {
    pub(super) span: Span,
    pub(super) property: Option<&'ast str>,
}

enum ExportsRoot {
    Found(Span),
    DirectWrite(Span),
    Other,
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

fn is_replaced_by_later_export<'a>(
    mut parents: impl Iterator<Item = AstKind<'a>>,
    write_span: Span,
    chosen_span: Span,
) -> bool {
    if write_span.end > chosen_span.start {
        return false;
    }
    let Some(first) = parents.find(|kind| !is_transparent_wrapper(*kind)) else {
        return false;
    };
    if !matches!(first, AstKind::ExpressionStatement(_)) {
        return false;
    }
    let Some(AstKind::Program(program)) = parents.next() else {
        return false;
    };
    if parents.next().is_some() {
        return false;
    }
    !program.body.iter().any(|stmt| {
        let span = stmt.span();
        span.start > write_span.start
            && span.start <= chosen_span.start
            && matches!(stmt, Statement::ReturnStatement(_))
    })
}

impl<'ast> Collector<'_, 'ast> {
    /// Writes to `module.exports` besides the chosen top-level `module.exports = ...`
    /// assignment. Detects assignments, updates (`++`/`--`), `delete`,
    /// `Object.assign` targeting `module`, `module.exports`, or a property of it,
    /// and mutating array methods (`push`, `unshift`, `splice`, `pop`, `shift`,
    /// `sort`, `reverse`, `fill`, `copyWithin`). Other forms such as
    /// `Object.defineProperty` are not detected. Direct top-level writes strictly
    /// before `chosen_span` with no intervening top-level `return` are ignored
    /// because `chosen_span` replaces `module.exports`.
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
            ExportsRoot::DirectWrite(write) => {
                return (!is_replaced_by_later_export(parents, write, chosen_span)).then_some(
                    CommonJsWrite {
                        span: write,
                        property: None,
                    },
                );
            }
            ExportsRoot::Other => return None,
        };
        let (mut span, mut path) = (exports_span, MemberPath::new());
        for parent in parents.by_ref() {
            if is_transparent_wrapper(parent) || path.step(parent, span) {
                span = parent.span();
                continue;
            }
            let write = self.write_span(parent, span, &path, chosen_span)?;
            if is_replaced_by_later_export(parents, write.span, chosen_span) {
                return None;
            }
            return Some(write);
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
    ) -> Option<CommonJsWrite<'ast>> {
        match parent {
            AstKind::AssignmentExpression(set) if set.left.span() == span => {
                (path.has_member() || set.span != chosen_span).then_some(CommonJsWrite {
                    span: set.span,
                    property: path.target(false),
                })
            }
            AstKind::UpdateExpression(upd) if upd.argument.span() == span => Some(CommonJsWrite {
                span: upd.span,
                property: path.target(false),
            }),
            AstKind::UnaryExpression(unary) if unary.operator == UnaryOperator::Delete => {
                Some(CommonJsWrite {
                    span: unary.span,
                    property: path.target(false),
                })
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
    ) -> Option<CommonJsWrite<'ast>> {
        if call.callee.span() == span {
            return path.is_mutating_call().then(|| CommonJsWrite {
                span: call.span,
                property: path.target(true),
            });
        }
        self.assigns_to(call, span).then(|| CommonJsWrite {
            span: call.span,
            property: path.target(false),
        })
    }
}
