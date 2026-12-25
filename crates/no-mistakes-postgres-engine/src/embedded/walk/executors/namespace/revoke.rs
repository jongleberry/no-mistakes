use super::{super::ScopeVisitor, aggregate::is_plain_object, Escape, EscapeKind, Origin};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression, VariableDeclarator};

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn begin_const_object_exemption(
        &mut self,
        declarator: &VariableDeclarator<'_>,
    ) -> Option<u32> {
        if !self.executor_options.preserve_sql_receiver_identity
            || !self.declaring_plain_const
            || !matches!(declarator.id, BindingPattern::BindingIdentifier(_))
        {
            return None;
        }
        let Expression::ObjectExpression(obj) = unwrap_ts_wrappers(declarator.init.as_ref()?)
        else {
            return None;
        };
        if !is_plain_object(obj) {
            return None;
        }
        self.member_query_proof
            .exempt_object_spans
            .insert(obj.span.start);
        Some(obj.span.start)
    }

    pub(in crate::embedded::walk) fn end_const_object_exemption(&mut self, span: Option<u32>) {
        if let Some(span) = span {
            self.member_query_proof.exempt_object_spans.remove(&span);
        }
    }

    pub(super) fn revoke_receiver_at(
        &mut self,
        receiver: &Expression<'_>,
        kind: EscapeKind,
        call_span: Option<(u32, u32)>,
    ) {
        if let Expression::Identifier(name) = unwrap_ts_wrappers(receiver) {
            self.escape_query_capture(name.name.as_str());
        }
        match unwrap_ts_wrappers(receiver) {
            Expression::ConditionalExpression(value) => {
                self.revoke_receiver_at(&value.consequent, kind, call_span);
                self.revoke_receiver_at(&value.alternate, kind, call_span);
                return;
            }
            Expression::LogicalExpression(value) => {
                self.revoke_receiver_at(&value.left, kind, call_span);
                self.revoke_receiver_at(&value.right, kind, call_span);
                return;
            }
            Expression::SequenceExpression(value) => {
                if let Some(last) = value.expressions.last() {
                    self.revoke_receiver_at(last, kind, call_span);
                }
                return;
            }
            _ => {}
        }
        let mut origins = self.member_origins(receiver);
        if origins.is_empty() {
            origins = self.aggregate_member_origins(receiver).to_vec();
        }
        for origin in self.aggregate_all_origins(receiver) {
            if !origins.contains(&origin) {
                origins.push(origin);
            }
        }
        self.push_escape_origins(origins, kind, call_span);
    }

    pub(in crate::embedded::walk) fn revoke_binding_origin(&mut self, scope_id: u32, name: String) {
        self.push_escape_origins(
            vec![Origin::Binding(scope_id, name)],
            EscapeKind::Exposed,
            None,
        );
    }

    fn push_escape_origins(
        &mut self,
        origins: Vec<Origin>,
        kind: EscapeKind,
        call_span: Option<(u32, u32)>,
    ) {
        let owner = self
            .member_query_proof
            .function_ids
            .last()
            .copied()
            .unwrap_or(0);
        let event = self.member_query_proof.next_event;
        self.member_query_proof.next_event += 1;
        for origin in origins {
            self.member_query_proof
                .escapes
                .entry(origin)
                .or_default()
                .push(Escape {
                    owner,
                    event,
                    in_loop: self.loop_depth > 0,
                    kind,
                    call_span,
                });
        }
    }
}
