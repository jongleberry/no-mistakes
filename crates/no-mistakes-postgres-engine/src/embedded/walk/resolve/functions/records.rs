//! Fresh records returned by straight-line local SQL builders.
use super::{body::LocalBinding, call, provenance::RecoveredSql, FxHashMap, ScopeVisitor};
use crate::embedded::walk::{resolve::compose::tag_shadowed, variants::Recovered};
use oxc_ast::ast::{
    BindingPattern, Expression, ObjectExpression, ObjectPropertyKind, PropertyKey,
    StaticMemberExpression,
};

pub(super) type Fields = FxHashMap<String, Option<Returned>>;
pub(super) enum Returned {
    Sql(RecoveredSql),
    Record(Fields),
}

// Require distinct local builders. Two properties sharing a mutable builder
// would need to observe each other's later appends.
pub(super) fn collect(
    object: &ObjectExpression<'_>,
    names: &FxHashMap<String, LocalBinding>,
    values: &[RecoveredSql],
    mut inline: impl FnMut(&Expression<'_>) -> Option<RecoveredSql>,
) -> Option<Returned> {
    fn visit(
        object: &ObjectExpression<'_>,
        names: &FxHashMap<String, LocalBinding>,
        values: &[RecoveredSql],
        seen: &mut crate::fx::FxHashSet<usize>,
        inline: &mut impl FnMut(&Expression<'_>) -> Option<RecoveredSql>,
    ) -> Option<Returned> {
        let mut fields = Fields::default();
        for entry in &object.properties {
            let ObjectPropertyKind::ObjectProperty(prop) = entry else {
                return None;
            };
            let key = key(&prop.key)?;
            // Keep the key even for opaque values so duplicate keys still fail.
            let value = match prop.value.get_inner_expression() {
                Expression::Identifier(id) => match names.get(id.name.as_str()) {
                    Some(binding) if binding.immutable || seen.insert(binding.index) => {
                        Some(Returned::Sql(values[binding.index].clone()))
                    }
                    Some(_) => return None,
                    None => None,
                },
                Expression::ObjectExpression(child) => {
                    Some(visit(child, names, values, seen, inline)?)
                }
                other if references_builder(other, names) => return None,
                tag @ Expression::TaggedTemplateExpression(_) => inline(tag).map(Returned::Sql),
                _ => None,
            };
            if fields.insert(key, value).is_some() {
                return None;
            }
        }
        Some(Returned::Record(fields))
    }
    visit(object, names, values, &mut Default::default(), &mut inline)
}

// An opaque sibling may run code, but cannot mutate a local builder
// unless it can reach it. Include references captured in closures.
pub(super) fn references_builder(
    expr: &Expression<'_>,
    names: &FxHashMap<String, LocalBinding>,
) -> bool {
    use oxc_ast_visit::Visit;
    struct References<'a>(&'a FxHashMap<String, LocalBinding>, bool);
    impl<'a> Visit<'a> for References<'_> {
        fn visit_identifier_reference(&mut self, id: &oxc_ast::ast::IdentifierReference<'a>) {
            self.1 |= self
                .0
                .get(id.name.as_str())
                .is_some_and(|binding| !binding.immutable);
        }
    }
    let mut references = References(names, false);
    references.visit_expression(expr);
    references.1
}

fn key(key: &PropertyKey<'_>) -> Option<String> {
    if key.is_computed() {
        return None;
    }
    let name = no_mistakes_ts_facts::ast::property_key_name(key)?;
    (name != "__proto__").then(|| name.into_owned())
}

impl ScopeVisitor<'_> {
    fn returned_fields(&self, expr: &Expression<'_>) -> Option<&Fields> {
        let Expression::CallExpression(call) = expr.get_inner_expression() else {
            return None;
        };
        let Expression::Identifier(id) = call.callee.get_inner_expression() else {
            return None;
        };
        if call.optional || self.shadowed_locally(id.name.as_str()) {
            return None;
        }
        self.functions.records.get(id.name.as_str())
    }

    fn returned_sql(&self, expr: &Expression<'_>, value: &Returned) -> Option<Recovered> {
        let Returned::Sql(sql) = value else {
            return None;
        };
        let Expression::CallExpression(site) = expr.get_inner_expression() else {
            return None;
        };
        if call::hides_fragment(
            sql,
            site,
            &mut |name| tag_shadowed(name, self),
            self.functions.imported_sql_tags(),
        ) {
            return None;
        }
        let mut value = Recovered::empty(sql.line);
        value.sql.clone_from(&sql.sql);
        value.positions.clone_from(&sql.positions);
        value.origins.clone_from(&sql.origins);
        value.invocations.clone_from(&sql.invocations);
        value.invocations.record(sql.sql.len(), site.span.start);
        value.fragment = true;
        // The selected property has exactly one known SQL alternative.
        value.enumerated = true;
        Some(value)
    }

    pub(in crate::embedded::walk) fn returned_member(
        &self,
        member: &StaticMemberExpression<'_>,
    ) -> Option<Vec<Recovered>> {
        let field = self
            .returned_fields(&member.object)?
            .get(member.property.name.as_str())?
            .as_ref()?;
        Some(vec![self.returned_sql(&member.object, field)?])
    }

    pub(in crate::embedded::walk) fn bind_returned_fields(
        &mut self,
        pattern: &BindingPattern<'_>,
        expr: &Expression<'_>,
    ) -> Option<()> {
        let fields = self.returned_fields(expr)?;
        let mut bindings = Vec::new();
        self.project_fields(expr, pattern, fields, &mut bindings)?;
        for (name, value) in bindings {
            self.set_variants(&name, Some(vec![value]), false);
        }
        Some(())
    }

    fn project_fields(
        &self,
        expr: &Expression<'_>,
        pattern: &BindingPattern<'_>,
        fields: &Fields,
        out: &mut Vec<(String, Recovered)>,
    ) -> Option<()> {
        let BindingPattern::ObjectPattern(object) = pattern else {
            return None;
        };
        if object.rest.is_some() {
            return None;
        }
        let mut seen = crate::fx::FxHashSet::default();
        for prop in &object.properties {
            let name = key(&prop.key)?;
            let Some(field) = fields.get(&name)? else {
                // An opaque value can trigger a default or a nested getter.
                if matches!(prop.value, BindingPattern::BindingIdentifier(_)) {
                    continue;
                }
                return None;
            };
            if !seen.insert(name) {
                return None;
            }
            // A proven query or record cannot trigger the default.
            let target = match &prop.value {
                BindingPattern::AssignmentPattern(default) => &default.left,
                other => other,
            };
            match (target, field) {
                (BindingPattern::BindingIdentifier(id), Returned::Sql(_)) => {
                    out.push((id.name.to_string(), self.returned_sql(expr, field)?));
                }
                (BindingPattern::BindingIdentifier(_), Returned::Record(_)) => {}
                (_, Returned::Record(child)) => self.project_fields(expr, target, child, out)?,
                _ => return None,
            }
        }
        Some(())
    }
}
