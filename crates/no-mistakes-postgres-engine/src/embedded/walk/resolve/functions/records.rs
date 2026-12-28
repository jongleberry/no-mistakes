//! Fresh records returned by straight-line local SQL builders.
use super::{call, provenance::RecoveredSql, FxHashMap, ScopeVisitor};
use crate::embedded::walk::{resolve::compose::tag_shadowed, variants::Recovered};
use oxc_ast::ast::{
    BindingPattern, Expression, ObjectExpression, ObjectPropertyKind, PropertyKey,
    StaticMemberExpression,
};

pub(super) type Fields = FxHashMap<String, Returned>;
pub(super) enum Returned {
    Sql(RecoveredSql),
    Record(Fields),
}

// Require distinct local builders. Two properties sharing a mutable builder
// would need to observe each other's later appends.
pub(super) fn collect(
    object: &ObjectExpression<'_>,
    names: &FxHashMap<String, usize>,
    values: &[RecoveredSql],
    mut inline: impl FnMut(&Expression<'_>) -> Option<RecoveredSql>,
) -> Option<Returned> {
    fn visit(
        object: &ObjectExpression<'_>,
        names: &FxHashMap<String, usize>,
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
            let value = match prop.value.get_inner_expression() {
                Expression::Identifier(id) => {
                    let index = *names.get(id.name.as_str())?;
                    if !seen.insert(index) {
                        return None;
                    }
                    Returned::Sql(values[index].clone())
                }
                Expression::ObjectExpression(child) => visit(child, names, values, seen, inline)?,
                tag @ Expression::TaggedTemplateExpression(_) => Returned::Sql(inline(tag)?),
                _ => return None,
            };
            if fields.insert(key, value).is_some() {
                return None;
            }
        }
        Some(Returned::Record(fields))
    }
    visit(object, names, values, &mut Default::default(), &mut inline)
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
            .get(member.property.name.as_str())?;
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
            let field = fields.get(&name)?;
            if !seen.insert(name) {
                return None;
            }
            // A proven query or record cannot trigger the default.
            let target = match &prop.value {
                BindingPattern::AssignmentPattern(default) => &default.left,
                other => other,
            };
            match (target, field) {
                (BindingPattern::BindingIdentifier(id), _) => {
                    out.push((id.name.to_string(), self.returned_sql(expr, field)?));
                }
                (_, Returned::Record(child)) => self.project_fields(expr, target, child, out)?,
                _ => return None,
            }
        }
        Some(())
    }
}
