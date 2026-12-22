use super::{
    expression, unwrap_ts_wrappers, Arm, ComputedMemberExpression, Expression, GetSpan, Node,
    ScopeVisitor, StaticMemberExpression,
};

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn use_closed_static_member(
        &mut self,
        member: &StaticMemberExpression<'_>,
    ) {
        if let Some(arms) = super::imported_record::lookup_namespace_member(self, member) {
            if !self.head_calls_only && !self.literal_objects.member_uses.contains(&member.span) {
                super::imported_record::record_escapes(self, &arms, false);
            }
            return;
        }
        let key = Arm {
            node: Node::Text(member.property.name.to_string()),
            choices: Vec::new(),
            root: None,
            provenance: None,
            type_annotation: false,
        };
        self.use_closed_member(member.span, &member.object, Some(vec![key]));
    }
    pub(in crate::embedded::walk) fn use_closed_computed_member(
        &mut self,
        member: &ComputedMemberExpression<'_>,
    ) {
        let keys = super::expression::lookup_key(self, &member.expression, 8);
        self.use_closed_member(member.span, &member.object, keys);
    }
    fn use_closed_member(
        &mut self,
        span: oxc_span::Span,
        object: &Expression<'_>,
        keys: Option<Vec<Arm>>,
    ) {
        if self.head_calls_only {
            return;
        }
        let Some(source) = expression(self, object, 8) else {
            return;
        };
        let roots = source
            .iter()
            .filter(|arm| match &arm.node {
                Node::Text(_) | Node::Index(_) => false,
                Node::Array(items) | Node::Set(items) => {
                    items.iter().any(|item| !matches!(item, Node::Text(_)))
                }
                Node::Object(_) | Node::ImportedRecord(_) => true,
            })
            .filter_map(|arm| arm.root.clone())
            .collect();
        let selected = keys.and_then(|keys| super::expression::select(source.clone(), keys));
        let consumed = self.literal_objects.member_uses.contains(&span);
        let scalar = selected.as_ref().is_some_and(|arms| {
            arms.iter()
                .all(|arm| matches!(arm.node, Node::Text(_) | Node::ImportedRecord(_)))
        });
        if !consumed {
            match &selected {
                Some(arms) => super::imported_record::record_escapes(self, arms, true),
                None => super::imported_record::record_escapes(self, &source, false),
            }
        }
        if scalar || consumed {
            self.literal_objects
                .member_uses
                .push(unwrap_ts_wrappers(object).span());
        } else {
            self.poison_closed_roots(roots);
        }
    }
}
