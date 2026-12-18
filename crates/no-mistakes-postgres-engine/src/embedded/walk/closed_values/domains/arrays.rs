use super::uses::Uses;
use super::{
    static_property_key_name, unwrap_ts_wrappers, Arc, ArrayExpression, ArrayExpressionElement,
    BindingPattern, Declaration, Domains, Expression, ObjectPropertyKind, Program, Row, Rows,
    ScopeVisitor, Statement,
};
use crate::fx::FxHashSet;
use no_mistakes_ts_facts::ast::js_literal;
use oxc_ast_visit::Visit;
impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn collect_domains(&mut self, program: &Program<'_>) {
        if self.head_calls_only {
            return;
        }
        let domains = &mut self.literal_objects.closed.domains;
        let mut candidates = Vec::new();
        let mut uses = Uses::default();
        let mut spreads = Vec::new();
        let mut strings = crate::fx::FxHashSet::default();
        for stmt in &program.body {
            let decl = match stmt {
                Statement::VariableDeclaration(v) => v,
                Statement::ExportDeclaration(e) => {
                    let Declaration::VariableDeclaration(v) = &e.declaration else {
                        continue;
                    };
                    v
                }
                _ => continue,
            };
            if !decl.kind.is_const() {
                continue;
            }
            for item in &decl.declarations {
                let BindingPattern::BindingIdentifier(name) = &item.id else {
                    continue;
                };
                if let Some(Expression::ArrayExpression(array)) =
                    item.init.as_ref().map(unwrap_ts_wrappers)
                {
                    let name = name.name.to_string();
                    let narrow = item.type_annotation.is_none()
                        && item.init.as_ref().is_some_and(|init| {
                            matches!(
                                super::super::relation::unwrap_const_preserving(init),
                                (Expression::ArrayExpression(_), true)
                            )
                        });
                    let mut primitive = true;
                    for element in &array.elements {
                        if let ArrayExpressionElement::SpreadElement(spread) = element {
                            if let Expression::Identifier(source) =
                                unwrap_ts_wrappers(&spread.argument)
                            {
                                uses.safe.insert(source.span.start);
                                if !strings.contains(source.name.as_str()) {
                                    primitive = false;
                                    spreads.push((name.clone(), source.name.to_string()));
                                }
                            } else {
                                primitive = false;
                            }
                        } else {
                            primitive &= matches!(
                                element.as_expression().map(unwrap_ts_wrappers),
                                Some(Expression::StringLiteral(_))
                            );
                        }
                    }
                    if primitive {
                        strings.insert(name.clone());
                    }
                    candidates.push((name, array, item.type_annotation.as_deref(), narrow));
                }
            }
        }
        if candidates.is_empty() {
            return;
        }
        uses.visit_program(program);
        for (name, start, end, array) in uses.elements {
            if uses
                .references
                .get(&name)
                .is_some_and(|refs| refs.range(start..end).next().is_some())
            {
                uses.unsafe_names.insert(array);
            }
        }
        // Spreading copies references. A write through any copy invalidates
        // the shared rows in its sources, including transitive spreads.
        for (copy, source) in spreads.into_iter().rev() {
            if uses.unsafe_names.contains(&copy) {
                uses.unsafe_names.insert(source);
            }
        }
        domains.guards = uses.guards;
        for (name, array, annotation, narrow) in candidates {
            if !uses.unsafe_names.contains(&name) {
                if let Some((rows, widened)) = rows(array, domains) {
                    if annotation
                        .is_some_and(|ty| super::types::matches_tuple(&ty.type_annotation, &rows))
                    {
                        domains
                            .widened_fields
                            .insert(name.clone(), FxHashSet::default());
                    } else if let Some(fields) = widened.filter(|_| narrow) {
                        domains.widened_fields.insert(name.clone(), fields);
                    }
                    domains.arrays.insert(name, Arc::new(rows));
                }
            }
        }
    }
}
// Assertions erase at runtime but may widen the type of a spread, a row,
// or a single field. Keep the runtime value and revoke only type evidence.
fn runtime<'a>(expr: &'a Expression<'a>, exact: &mut bool) -> &'a Expression<'a> {
    let value = unwrap_ts_wrappers(expr);
    let (preserved, _) = super::super::relation::unwrap_const_preserving(expr);
    *exact &= std::ptr::eq(value, preserved);
    value
}
// A contextual object type interrupts the array's const context. The
// row or a field can restore it with its own literal assertion.
fn contextual(mut row: &Expression<'_>) -> bool {
    while let Expression::ParenthesizedExpression(inner) = row {
        row = &inner.expression;
    }
    matches!(row, Expression::TSSatisfiesExpression(_))
        && !super::super::relation::unwrap_const_preserving(row).1
}
fn rows(
    array: &ArrayExpression<'_>,
    domains: &Domains,
) -> Option<(Rows, Option<FxHashSet<String>>)> {
    let mut widened = FxHashSet::default();
    let mut exact_elements = true;
    let mut rows = Rows {
        items: vec![],
        count: 0,
    };
    for element in &array.elements {
        if let ArrayExpressionElement::SpreadElement(spread) = element {
            let Expression::Identifier(id) = runtime(&spread.argument, &mut exact_elements) else {
                return None;
            };
            if let Some(fields) = domains.widened_fields.get(id.name.as_str()) {
                widened.extend(fields.iter().cloned());
            } else {
                exact_elements = false;
            }
            let source = domains.arrays.get(id.name.as_str())?;
            rows.count = rows.count.saturating_add(source.count);
            if rows.count <= 64 {
                rows.items.extend_from_slice(&source.items)
            }
            continue;
        }
        let expression = element.as_expression()?;
        let row = match runtime(expression, &mut exact_elements) {
            Expression::StringLiteral(s) => {
                Row::from_iter([(String::new(), js_literal(s).into_owned())])
            }
            Expression::ObjectExpression(o) => {
                let contextual = contextual(expression);
                let mut row = Row::default();
                for property in &o.properties {
                    let ObjectPropertyKind::ObjectProperty(p) = property else {
                        return None;
                    };
                    let mut exact_field =
                        !contextual || super::super::relation::unwrap_const_preserving(&p.value).1;
                    let Expression::StringLiteral(value) = runtime(&p.value, &mut exact_field)
                    else {
                        return None;
                    };
                    let key = static_property_key_name(&p.key)?;
                    if p.key.is_computed() || key == "__proto__" || key.is_empty() {
                        return None;
                    }
                    if !exact_field {
                        widened.insert(key.to_string());
                    }
                    row.insert(key.to_string(), js_literal(value).into_owned());
                }
                row
            }
            _ => return None,
        };
        rows.count = rows.count.saturating_add(1);
        if rows.count <= 64 {
            rows.items.push(row)
        }
    }
    (rows.count > 0).then_some((rows, exact_elements.then_some(widened)))
}
