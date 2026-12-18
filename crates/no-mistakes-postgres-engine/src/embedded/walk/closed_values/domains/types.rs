use super::{
    Arc, BindingIdentifier, BindingPattern, Domain, FormalParameter, Row, Rows, ScopeVisitor,
    TSLiteral, TSType, TSTypeQueryExprName,
};
impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn bind_domain_parameter(&mut self, p: &FormalParameter<'_>) {
        let BindingPattern::BindingIdentifier(id) = &p.pattern else {
            return;
        };
        if p.optional || p.initializer.is_some() || !self.stable_primitives.contains(&id.span.start)
        {
            return;
        }
        if let Some(ty) = &p.type_annotation {
            self.bind_typed(id, &ty.type_annotation)
        }
    }
    fn identifier_strings(&self, ty: &TSType<'_>) -> Option<Vec<String>> {
        if let TSType::TSUnionType(union) = ty {
            let mut unique = std::collections::BTreeSet::new();
            let mut values = Vec::new();
            for part in &union.types {
                for value in super::super::types::strings(self, part, 8, true)? {
                    if unique.insert(value.clone()) {
                        values.push(value)
                    }
                }
            }
            return Some(values);
        }
        if matches!(ty, TSType::TSTypeReference(_) | TSType::TSLiteralType(_)) {
            return super::super::types::strings(self, ty, 8, true);
        }
        None
    }
    pub(super) fn bind_typed(&mut self, id: &BindingIdentifier<'_>, ty: &TSType<'_>) {
        let (rows, field) = if let Some(projection) = self.indexed_domain(ty) {
            projection
        } else {
            let Some(values) = self.identifier_strings(ty) else {
                return;
            };
            let count = values.len();
            let items = values
                .into_iter()
                .map(|v| Row::from_iter([(String::new(), v)]))
                .collect();
            (Arc::new(Rows { items, count }), None)
        };
        self.domain_bind(
            id.name.as_str(),
            Domain {
                id: id.span.start,
                rows,
                field,
                typed: true,
                after: 0,
            },
        )
    }
    pub(in crate::embedded::walk::closed_values) fn indexed_primitive(
        &self,
        ty: &TSType<'_>,
    ) -> bool {
        self.indexed_domain(ty).is_some_and(|(rows, field)| {
            rows.items
                .iter()
                .all(|row| row.contains_key(field.as_deref().unwrap_or("")))
        })
    }
    fn indexed_domain(&self, ty: &TSType<'_>) -> Option<(Arc<Rows>, Option<String>)> {
        let TSType::TSIndexedAccessType(idx) = ty else {
            return None;
        };
        let (idx, field) = if let TSType::TSLiteralType(literal) = &idx.index_type {
            let TSLiteral::StringLiteral(key) = &literal.literal else {
                return None;
            };
            let TSType::TSIndexedAccessType(inner) = &idx.object_type else {
                return None;
            };
            (
                inner,
                Some(no_mistakes_ts_facts::ast::js_literal(key).into_owned()),
            )
        } else {
            (idx, None)
        };
        if !matches!(idx.index_type, TSType::TSNumberKeyword(_)) {
            return None;
        }
        let mut object = &idx.object_type;
        while let TSType::TSParenthesizedType(inner) = object {
            object = &inner.type_annotation;
        }
        let TSType::TSTypeQuery(query) = object else {
            return None;
        };
        let TSTypeQueryExprName::IdentifierReference(name) = &query.expr_name else {
            return None;
        };
        if !self.domains().literal_types.contains(name.name.as_str()) {
            return None;
        }
        let rows = self.array_rows(name.name.as_str())?;
        Some((rows, field))
    }
}
