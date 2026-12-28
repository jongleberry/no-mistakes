//! Capture values at observable sinks while the embedded walk still has their bindings.
use super::{resolve, ScopeVisitor};
use crate::embedded::{helpers::sentinel, placeholders, tags};
use crate::executed_source::{SqlOutput, SqlOutputKind};
use crate::fx::{FxHashMap, FxHashSet};
use crate::{EmbeddedSqlKind, EmbeddedSqlOptions, TrustedSqlTag};
use no_mistakes_ts_facts::{
    ast::{js_literal, module_export_name},
    syntax_helpers::unwrap_ts_wrappers,
};
use oxc_ast::ast::{self, Expression, ImportDeclarationSpecifier};
use oxc_span::{GetSpan, Span};
use std::collections::BTreeSet;

mod sinks;

#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    pub outputs: Vec<SqlOutput>,
    pub executions: FxHashMap<(u32, u32), Vec<TrustedSqlTag>>,
}

#[derive(Default)]
pub(super) struct State {
    pub(super) facts: Facts,
    helpers: FxHashMap<String, TrustedSqlTag>,
    parameters: FxHashSet<u32>,
    // Only requested extractions pay for provenance. Scope IDs never repeat across siblings.
    bindings: FxHashMap<u32, FxHashMap<String, Value>>,
}

impl State {
    pub(super) fn import(
        &mut self,
        import: &ast::ImportDeclaration<'_>,
        spec: &ImportDeclarationSpecifier<'_>,
        options: &EmbeddedSqlOptions,
    ) {
        let (local, name) = match spec {
            ImportDeclarationSpecifier::ImportSpecifier(s) if !s.import_kind.is_type() => {
                (s.local.name.as_str(), module_export_name(&s.imported))
            }
            ImportDeclarationSpecifier::ImportDefaultSpecifier(s) => {
                (s.local.name.as_str(), "default".into())
            }
            _ => return,
        };
        let module = js_literal(&import.source);
        if let Some(helper) = options
            .sql_output_helpers
            .iter()
            .flatten()
            .find(|h| h.module == module && h.name == name)
        {
            self.helpers.insert(local.into(), helper.clone());
        }
    }
}

#[derive(Default, Clone)]
pub(super) struct Value {
    helpers: BTreeSet<TrustedSqlTag>,
    text: Option<String>,
    unresolved: bool,
}

impl ScopeVisitor<'_> {
    fn output_binding(&self, name: &str) -> Option<Value> {
        let binding = self.binding(name)?;
        let mut value = self
            .outputs
            .as_ref()?
            .bindings
            .get(&self.capture_scope(name)?)?
            .get(name)?
            .clone();
        if let Some(sql) = &binding.sql {
            value.text = Some(sql.clone());
        }
        value.unresolved |= binding.kind == EmbeddedSqlKind::Dynamic;
        Some(value)
    }

    fn output_value(&self, expr: &Expression<'_>, depth: u8) -> Option<Value> {
        let state = self.outputs.as_ref()?;
        let next = depth.checked_sub(1)?;
        match unwrap_ts_wrappers(expr) {
            Expression::Identifier(id) => self.output_binding(id.name.as_str()),
            Expression::TaggedTemplateExpression(tag)
                if tags::is_sql_tag(
                    &tag.tag,
                    &mut |name| resolve::compose::tag_shadowed(name, self),
                    self.functions.imported_sql_tags(),
                ) =>
            {
                let mut value = Value {
                    text: resolve::builder_fragment(expr, self),
                    ..Default::default()
                };
                for hole in &tag.quasi.expressions {
                    if let Some(part) = self.output_value(hole, next) {
                        value.helpers.extend(part.helpers);
                        value.unresolved |= part.unresolved;
                    }
                }
                Some(value)
            }
            Expression::CallExpression(call) => match unwrap_ts_wrappers(&call.callee) {
                Expression::Identifier(id)
                    if self.with_depth == 0 && !self.shadowed_locally(id.name.as_str()) =>
                {
                    let helper = state.helpers.get(id.name.as_str())?;
                    Some(Value {
                        helpers: BTreeSet::from([helper.clone()]),
                        text: None,
                        unresolved: true,
                    })
                }
                _ => {
                    let (base, links) = super::composed_builders::links_of(call)?;
                    let mut value = self.output_value(base, next)?;
                    for link in links {
                        self.append_output(&mut value, link, next);
                    }
                    let (text, kind) = resolve::compose::classify_init(expr, true, self);
                    value.unresolved |= kind == EmbeddedSqlKind::Dynamic || text.is_none();
                    value.text = text.or(value.text);
                    Some(value)
                }
            },
            _ => None,
        }
    }

    fn append_output(&self, value: &mut Value, call: &ast::CallExpression<'_>, depth: u8) {
        let arg = call.arguments.first().and_then(|a| a.as_expression());
        if let Some(part) = arg.and_then(|a| self.output_value(a, depth)) {
            value.helpers.extend(part.helpers);
            value.unresolved |= part.unresolved;
        } else if matches!(
            arg.map(unwrap_ts_wrappers),
            Some(Expression::TaggedTemplateExpression(_))
        ) || resolve::append::first_static_arg(call, self).is_none()
        {
            value.unresolved = true;
        }
    }

    fn publish_output(&mut self, kind: SqlOutputKind, span: Span, value: Value) {
        let (sql_text, positions) = value
            .text
            .map(|text| {
                let text = sentinel::replace_with_placeholders(&text);
                let (text, positions) = placeholders::publish_placeholders_with_positions(text);
                (Some(text), positions)
            })
            .unwrap_or_default();
        let complete = sql_text.is_some() && !value.unresolved && positions.is_empty();
        self.outputs
            .as_mut()
            .expect("requested outputs")
            .facts
            .outputs
            .push(SqlOutput {
                file_name: String::new(),
                kind,
                start: span.start,
                end: span.end,
                sql_text,
                complete,
                incomplete_reason: (!complete).then(|| "unresolved-sql-fragment".into()),
                helpers: value.helpers.into_iter().collect(),
            });
    }

    fn emit_output(&mut self, kind: SqlOutputKind, expr: &Expression<'_>) {
        if let Some(value) = self.output_value(expr, 32) {
            self.publish_output(kind, expr.span(), value);
        }
    }
}
