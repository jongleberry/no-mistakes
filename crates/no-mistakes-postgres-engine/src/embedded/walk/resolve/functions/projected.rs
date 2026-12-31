//! Save a fresh builder before its return makes it escape. Only a straight-line
//! helper with scalar inputs and one final record can reuse this snapshot.
use super::ScopeVisitor;
use crate::embedded::helpers::program::{Entry, Expr, Program, Stmt};
use crate::embedded::walk::imported;
use oxc_ast::ast::{BindingPattern, Expression};
use oxc_span::GetSpan;

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn capture_projected_builder(
        &mut self,
        expr: &Expression<'_>,
    ) -> Option<()> {
        let Expression::ObjectExpression(_) = expr else {
            return None;
        };
        let (_, name) = self.current_plain_function_key()?;
        let program = self.functions.programs.get(&name)?;
        let (key, builder) = project(program, expr.span().start)?;
        let binding = self.lookup(builder)?;
        if binding.variants_limit {
            return None;
        }
        let values = binding.variants?;
        if !values.iter().all(|v| v.fragment && !v.variants_truncated) {
            return None;
        }
        self.functions.projected.insert(name, (key, values));
        Some(())
    }

    pub(in crate::embedded::walk) fn bind_projected_builder(
        &mut self,
        pattern: &BindingPattern<'_>,
        expr: &Expression<'_>,
    ) -> Option<()> {
        let BindingPattern::ObjectPattern(object) = pattern else {
            return None;
        };
        let Expression::CallExpression(call) = expr.get_inner_expression() else {
            return None;
        };
        let Expression::Identifier(id) = call.callee.get_inner_expression() else {
            return None;
        };
        let name = id.name.as_str();
        if call.optional || object.rest.is_some() || self.shadowed_locally(name) {
            return None;
        }
        let (key, values) = self.functions.projected.get(name)?;
        let mut binding = None;
        for prop in &object.properties {
            let BindingPattern::BindingIdentifier(target) = &prop.value else {
                return None;
            };
            if prop.key.is_computed() {
                return None;
            }
            if no_mistakes_ts_facts::ast::property_key_name(&prop.key)? == key.as_str()
                && binding.replace(target.name.to_string()).is_some()
            {
                return None;
            }
        }
        let binding = binding?;
        imported::clause_args(self, call)?;
        let mut values = values.clone();
        for value in &mut values {
            value.invocations.record(value.sql.len(), call.span.start);
        }
        self.set_variants(&binding, Some(values), false);
        Some(())
    }
}

fn project(program: &Program, start: u32) -> Option<(String, &str)> {
    let (last, body) = program.body.split_last()?;
    let Stmt::Return(Some(Expr::Object(entries)), mark) = last else {
        return None;
    };
    if mark.origin != start
        || !program
            .params
            .iter()
            .all(|p| p.scalar && p.default.is_none())
    {
        return None;
    }
    let mut builder = None;
    for stmt in body {
        match stmt {
            Stmt::Let(name, init) if fresh(init) => {
                if builder.replace(name).is_some() {
                    return None;
                }
            }
            Stmt::Let(_, _) if builder.is_none() => {}
            Stmt::Expr(Expr::Append(_, _, _)) => {}
            _ => return None,
        }
    }
    let name = builder?;
    let mut field = None;
    let mut keys = crate::fx::FxHashSet::default();
    for entry in entries {
        let Entry::Prop(key, value) = entry else {
            return None;
        };
        if key == "__proto__" || !keys.insert(key) {
            return None;
        }
        match value {
            Expr::Ident(id) if id == name => {
                if field.replace(key.clone()).is_some() {
                    return None;
                }
            }
            Expr::Ident(_) | Expr::Number(_) | Expr::Bool(_) => {}
            _ => return None,
        }
    }
    Some((field?, name))
}

fn fresh(mut expr: &Expr) -> bool {
    while let Expr::Append(base, _, _) = expr {
        expr = base;
    }
    matches!(expr, Expr::Sql(..))
}
