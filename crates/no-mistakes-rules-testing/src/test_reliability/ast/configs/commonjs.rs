use super::super::Collector;
use super::changes::{is_transparent_wrapper, CHANGING};
use oxc_ast::ast::CallExpression;
use oxc_ast::AstKind;
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::UnaryOperator;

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

fn read_member(parent: AstKind<'_>, span: Span) -> Option<&str> {
    match parent {
        AstKind::StaticMemberExpression(read) if read.object.span() == span => {
            Some(read.property.name.as_str())
        }
        AstKind::ComputedMemberExpression(read) if read.object.span() == span => Some(""),
        _ => None,
    }
}

impl<'ast> Collector<'_, 'ast> {
    /// Whether the file writes `module.exports` again or modifies any part of it
    /// besides the chosen top-level `module.exports = ...` assignment.
    pub(super) fn commonjs_export_write(&self, chosen_span: Span) -> Option<Span> {
        let scope = self.bindings.semantic.scoping();
        let refs = scope.root_unresolved_references().get("module")?;
        refs.iter()
            .filter_map(|&ref_id| {
                let node_id = scope.get_reference(ref_id).node_id();
                self.commonjs_write(node_id, chosen_span)
            })
            .min_by_key(|span| span.start)
    }

    fn commonjs_write(&self, reference: NodeId, chosen_span: Span) -> Option<Span> {
        let nodes = self.bindings.semantic.nodes();
        let mut span = nodes.kind(reference).span();
        let mut parents = nodes.ancestor_kinds(reference);
        let exports_span = match self.find_exports_root(&mut parents, &mut span) {
            ExportsRoot::Found(found) => found,
            ExportsRoot::DirectWrite(write) => return Some(write),
            ExportsRoot::Other => return None,
        };
        let (mut span, mut member) = (exports_span, None);
        for parent in parents {
            if is_transparent_wrapper(parent) {
                span = parent.span();
                continue;
            }
            if let Some(name) = read_member(parent, span) {
                member = Some(name);
                span = parent.span();
                continue;
            }
            return self.write_span(parent, span, member, chosen_span);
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
        member: Option<&str>,
        chosen_span: Span,
    ) -> Option<Span> {
        match parent {
            AstKind::AssignmentExpression(set) if set.left.span() == span => {
                (member.is_some() || set.span != chosen_span).then_some(set.span)
            }
            AstKind::UpdateExpression(upd) if upd.argument.span() == span => Some(upd.span),
            AstKind::UnaryExpression(unary) if unary.operator == UnaryOperator::Delete => {
                Some(unary.span)
            }
            AstKind::CallExpression(call) => self.call_write_span(call, span, member),
            _ => None,
        }
    }

    fn call_write_span(
        &self,
        call: &CallExpression<'ast>,
        span: Span,
        member: Option<&str>,
    ) -> Option<Span> {
        if call.callee.span() == span {
            return member
                .is_some_and(|name| CHANGING.contains(&name))
                .then_some(call.span);
        }
        self.assigns_to(call, span).then_some(call.span)
    }
}
