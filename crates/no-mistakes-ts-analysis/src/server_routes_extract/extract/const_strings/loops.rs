use super::{ConstStringScopes, LocalValue};
use crate::server_routes_extract::lists::{Column, ImportedPath, List};
use no_mistakes_ts_facts::{ast::template_quasi_text, syntax_helpers::static_property_key_name};
use oxc_ast::ast::{
    Argument, BindingPattern, CallExpression, Expression, ForOfStatement, ForStatementLeft,
    VariableDeclarationKind,
};
use oxc_span::GetSpan;

pub(crate) enum Values {
    Known(Vec<String>),
    Import(ImportedPath),
    Unknown,
}

impl ConstStringScopes {
    pub(in crate::server_routes_extract::extract) fn note_loop(
        &mut self,
        stmt: &ForOfStatement<'_>,
    ) {
        let ForStatementLeft::VariableDeclaration(vars) = &stmt.left else {
            return;
        };
        if let [var] = vars.declarations.as_slice() {
            self.prepare(
                &var.id,
                &stmt.right,
                vars.kind == VariableDeclarationKind::Const,
            );
        }
    }

    pub(in crate::server_routes_extract::extract) fn note_callback(
        &mut self,
        call: &CallExpression<'_>,
    ) {
        let Expression::StaticMemberExpression(member) = &call.callee else {
            return;
        };
        if member.property.name != "forEach" {
            self.invalidate_list(&member.object);
            return;
        }
        let params = match call.arguments.first() {
            Some(Argument::ArrowFunctionExpression(f)) => &f.params,
            Some(Argument::FunctionExpression(f)) => &f.params,
            _ => return,
        };
        if let Some(first) = params.items.first() {
            self.prepare(&first.pattern, &member.object, true);
        }
    }

    fn prepare(&mut self, pattern: &BindingPattern<'_>, expr: &Expression<'_>, fixed: bool) {
        let mut bindings = Vec::new();
        let (mode, source) = self
            .iterable(expr)
            .unwrap_or(("items", expr.get_inner_expression()));
        let list = List::read(source);
        let mut data = list.as_ref();
        let mut imported = None;
        if let Expression::Identifier(id) = source {
            match self.lookup(id.name.as_str()) {
                Some(LocalValue::List(list)) => data = Some(list),
                None => imported = Some(id.name.to_string()),
                _ => {}
            }
        }
        let mut bind = |pat: &BindingPattern<'_>, column: Column| {
            let BindingPattern::BindingIdentifier(id) = pat else {
                return;
            };
            let values = if !fixed {
                Values::Unknown
            } else if let Some(local) = &imported {
                Values::Import(ImportedPath {
                    local: local.clone(),
                    column,
                    prefix: String::new(),
                    suffix: String::new(),
                })
            } else {
                data.and_then(|list| list.values(&column))
                    .map_or(Values::Unknown, Values::Known)
            };
            bindings.push((id.name.to_string(), values));
        };
        match (mode, pattern) {
            ("keys", _) => bind(pattern, Column::Key),
            ("entries", BindingPattern::ArrayPattern(pair)) => {
                if let Some(key) = pair.elements.first().and_then(|e| e.as_binding_pattern()) {
                    bind(key, Column::Key);
                }
                if let Some(value) = pair.elements.get(1).and_then(|e| e.as_binding_pattern()) {
                    if let BindingPattern::ObjectPattern(fields) = value {
                        for field in &fields.properties {
                            if let Some(key) = static_property_key_name(&field.key) {
                                bind(&field.value, Column::Field(key.into_owned()));
                            }
                        }
                    } else {
                        bind(value, Column::Value);
                    }
                }
            }
            ("items", _) => bind(pattern, Column::Item),
            _ => {}
        }
        self.pending.insert(pattern.span().start, bindings);
    }

    pub(in crate::server_routes_extract::extract) fn enter_loop(
        &mut self,
        pattern: &BindingPattern<'_>,
    ) {
        if let (Some(values), Some(scope)) = (
            self.pending.remove(&pattern.span().start),
            self.scopes.last_mut(),
        ) {
            for (name, value) in values {
                scope.insert(name, LocalValue::Iteration(value));
            }
        }
    }

    pub(in crate::server_routes_extract::extract) fn note_list(
        &mut self,
        var: &oxc_ast::ast::VariableDeclarator<'_>,
    ) {
        if self.module_scope() {
            if let (BindingPattern::BindingIdentifier(id), Some(list), Some(scope)) = (
                &var.id,
                var.init.as_ref().and_then(List::read),
                self.scopes.last_mut(),
            ) {
                scope.insert(id.name.to_string(), LocalValue::List(list));
            }
        }
    }

    pub(in crate::server_routes_extract::extract) fn iteration(
        &self,
        arg: &Argument<'_>,
    ) -> Option<Values> {
        let (name, prefix, suffix) = match arg.as_expression()?.get_inner_expression() {
            Expression::Identifier(id) => (id.name.as_str(), String::new(), String::new()),
            Expression::TemplateLiteral(t) => {
                let [Expression::Identifier(id)] = t.expressions.as_slice() else {
                    return None;
                };
                let [left, right] = t.quasis.as_slice() else {
                    return None;
                };
                left.value.cooked?;
                right.value.cooked?;
                (
                    id.name.as_str(),
                    template_quasi_text(left).to_string(),
                    template_quasi_text(right).to_string(),
                )
            }
            _ => return None,
        };
        let LocalValue::Iteration(values) = self.lookup(name)? else {
            return None;
        };
        Some(match values {
            Values::Known(items) => Values::Known(
                items
                    .iter()
                    .map(|item| format!("{prefix}{item}{suffix}"))
                    .collect(),
            ),
            Values::Import(path) => Values::Import(ImportedPath {
                prefix,
                suffix,
                ..path.clone()
            }),
            Values::Unknown => Values::Unknown,
        })
    }
}
