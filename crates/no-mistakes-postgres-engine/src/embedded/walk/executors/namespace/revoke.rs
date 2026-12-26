use super::{super::ScopeVisitor, aggregate::is_plain_object, Escape, EscapeKind, Origin};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression, ObjectPropertyKind, VariableDeclarator};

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
        if !is_plain_object(obj)
            || obj.properties.iter().any(|p| match p {
                ObjectPropertyKind::ObjectProperty(prop) => {
                    self.has_nested_or_compound_receiver(&prop.value, false)
                }
                ObjectPropertyKind::SpreadProperty(spread) => {
                    let arg =
                        crate::embedded::walk::inventory_helpers::unwrap_empty_object_fallback(
                            &spread.argument,
                        );
                    if matches!(arg, Expression::Identifier(_))
                        && self.all_opened_transaction_origins(arg, obj.span.start)
                    {
                        false
                    } else {
                        self.has_nested_or_compound_receiver(&spread.argument, false)
                    }
                }
                ObjectPropertyKind::MethodProperty(_) => false,
            })
        {
            return None;
        }
        self.member_query_proof
            .exempt_object_spans
            .insert(obj.span.start);
        Some(obj.span.start)
    }

    fn has_nested_or_compound_receiver(&self, expr: &Expression<'_>, in_compound: bool) -> bool {
        match unwrap_ts_wrappers(expr) {
            Expression::ConditionalExpression(value) => {
                self.has_nested_or_compound_receiver(&value.consequent, true)
                    || self.has_nested_or_compound_receiver(&value.alternate, true)
            }
            Expression::LogicalExpression(value) => {
                self.has_nested_or_compound_receiver(&value.left, true)
                    || self.has_nested_or_compound_receiver(&value.right, true)
            }
            Expression::SequenceExpression(value) => value
                .expressions
                .last()
                .is_some_and(|last| self.has_nested_or_compound_receiver(last, true)),
            other => {
                !self.aggregate_all_origins(other).is_empty()
                    || !self.aggregate_member_origins(other).is_empty()
                    || (in_compound && !self.member_origins(other).is_empty())
            }
        }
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
                self.revoke_receiver_at(&value.consequent, kind, None);
                self.revoke_receiver_at(&value.alternate, kind, None);
                return;
            }
            Expression::LogicalExpression(value) => {
                self.revoke_receiver_at(&value.left, kind, None);
                self.revoke_receiver_at(&value.right, kind, None);
                return;
            }
            Expression::SequenceExpression(value) => {
                if let Some(last) = value.expressions.last() {
                    self.revoke_receiver_at(last, kind, None);
                }
                return;
            }
            _ => {}
        }
        let mut origins = self.member_origins(receiver);
        if self.executor_options.preserve_sql_receiver_identity {
            if origins.is_empty() {
                origins = self.aggregate_member_origins(receiver).to_vec();
            }
            for origin in self.aggregate_all_origins(receiver) {
                if !origins.contains(&origin) {
                    origins.push(origin);
                }
            }
        } else if origins.is_empty() && kind == EscapeKind::MemberWrite {
            origins = self.aggregate_member_origins(receiver).to_vec();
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
            let origin_depth = match &origin {
                Origin::Binding(scope_id, _) => self
                    .member_query_proof
                    .scope_loop_depths
                    .get(scope_id)
                    .copied()
                    .unwrap_or(0),
                Origin::Module(_) | Origin::Export(_, _) => 0,
            };
            self.member_query_proof
                .escapes
                .entry(origin)
                .or_default()
                .push(Escape {
                    owner,
                    event,
                    in_loop: self.loop_depth > origin_depth,
                    kind,
                    call_span,
                });
        }
    }
}
