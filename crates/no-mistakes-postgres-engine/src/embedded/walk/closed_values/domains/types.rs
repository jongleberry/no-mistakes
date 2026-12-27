use super::{
    Arc, BindingIdentifier, BindingPattern, Domain, FormalParameter, Row, Rows, ScopeVisitor,
    TSLiteral, TSType, TSTypeQueryExprName,
};
impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn bind_domain_parameter(&mut self, p: &FormalParameter<'_>) {
        let BindingPattern::BindingIdentifier(id) = &p.pattern else {
            return;
        };
        if p.initializer.is_some() || !self.stable_primitives.contains(&id.span.start) {
            return;
        }
        let Some(ty) = &p.type_annotation else {
            return;
        };
        if matches!(ty.type_annotation, TSType::TSNumberKeyword(_)) && !p.optional {
            self.note_local_value(id, super::subsets::Local::Number);
        }
        if p.optional {
            if matches!(ty.type_annotation, TSType::TSStringKeyword(_)) {
                self.note_local_value(id, super::subsets::Local::OptionalString(id.span.start));
            } else if let Some(values) = self.optional_strings(&ty.type_annotation) {
                self.note_local_value(id, super::subsets::Local::Optional(values));
            }
            return;
        }
        self.bind_typed(id, &ty.type_annotation);
    }
    fn identifier_strings(&self, ty: &TSType<'_>) -> Option<Vec<String>> {
        if let TSType::TSUnionType(union) = ty {
            let mut unique = std::collections::BTreeSet::new();
            let mut values = Vec::new();
            for part in &union.types {
                for value in super::super::types::limited_strings(self, part, 8, true, 64)? {
                    if unique.insert(value.clone()) {
                        values.push(value);
                    }
                }
            }
            return Some(values);
        }
        if matches!(ty, TSType::TSTypeReference(_) | TSType::TSLiteralType(_)) {
            return super::super::types::limited_strings(self, ty, 8, true, 64);
        }
        None
    }
    /// The strings an optional parameter's type names, `undefined` aside.
    fn optional_strings(&self, ty: &TSType<'_>) -> Option<Vec<String>> {
        if let Some((rows, None)) = self.indexed_domain(ty) {
            // A list past the member cap keeps fewer rows than it counts.
            let complete = rows.count == rows.items.len();
            let strings = rows.items.iter().map(|row| row.get("").cloned());
            return complete.then(|| strings.collect()).flatten();
        }
        self.identifier_strings(ty)
    }
    pub(super) fn bind_typed(&mut self, id: &BindingIdentifier<'_>, ty: &TSType<'_>) {
        let (rows, field) = if let Some(projection) = self.indexed_domain(ty) {
            if projection.1.is_none()
                && !self.domains().stable_locals.contains(&id.span.start)
                && projection.0.items.iter().any(|row| !row.contains_key(""))
            {
                return;
            }
            projection
        } else {
            let Some(values) = self.identifier_strings(ty) else {
                self.defer_binding(id, ty);
                return;
            };
            let count = values.len();
            let items = values
                .into_iter()
                .map(|v| Row::from_iter([(String::new(), v)]))
                .collect();
            (Arc::new(Rows::plain(items, count)), None)
        };
        self.domain_bind(
            id.name.as_str(),
            Domain {
                id: id.span.start,
                rows,
                field,
                typed: true,
                after: 0,
                until: u32::MAX,
            },
        );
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
            (inner, Some(key.value.as_str()?.to_owned()))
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
        if field.is_none() {
            if let Some(rows) = self.member_rows(name.name.as_str()) {
                return Some((rows, None));
            }
        }
        let widened = self.domains().widened_fields.get(name.name.as_str())?;
        if field
            .as_ref()
            .map_or(!widened.is_empty(), |key| widened.contains(key))
        {
            return None;
        }
        // A type query reads the declared tuple even when its runtime array escapes via export.
        let name = name.name.as_str();
        if self.domain_scope(name) != Some(0) {
            return None;
        }
        let rows = self.domains().arrays.get(name)?.clone();
        Some((rows, field))
    }
}

// An explicit annotation wins over the initializer. Reuse the runtime rows
// only when each tuple element proves exactly the corresponding literals.
pub(super) fn matches_tuple(mut ty: &TSType<'_>, rows: &Rows) -> bool {
    use oxc_ast::ast::TSTypeOperatorOperator;
    if let TSType::TSTypeOperatorType(op) = ty {
        if op.operator == TSTypeOperatorOperator::Readonly {
            ty = &op.type_annotation;
        }
    }
    let TSType::TSTupleType(tuple) = ty else {
        return false;
    };
    tuple.element_types.len() == rows.count
        && rows.count == rows.items.len()
        && tuple
            .element_types
            .iter()
            .zip(&rows.items)
            .all(|(e, row)| e.as_ts_type().is_some_and(|ty| matches_element(ty, row)))
}

fn matches_element(ty: &TSType<'_>, row: &Row) -> bool {
    use no_mistakes_ts_facts::syntax_helpers::cooked_property_key_name;
    use oxc_ast::ast::TSSignature;
    if let Some(value) = row.get("") {
        return literal_matches(ty, value);
    }
    let TSType::TSTypeLiteral(object) = ty else {
        return false;
    };
    object.members.len() == row.len()
        && row.iter().all(|(name, value)| {
            object.members.iter().any(|member| {
                let TSSignature::TSPropertySignature(p) = member else {
                    return false;
                };
                !p.optional
                    && !p.key.is_computed()
                    && cooked_property_key_name(&p.key).as_deref() == Some(name.as_str())
                    && p.type_annotation
                        .as_ref()
                        .is_some_and(|a| literal_matches(&a.type_annotation, value))
            })
        })
}
fn literal_matches(ty: &TSType<'_>, value: &str) -> bool {
    matches!(ty,TSType::TSLiteralType(lit) if matches!(&lit.literal,TSLiteral::StringLiteral(text) if text.value.as_str() == Some(value)))
}
