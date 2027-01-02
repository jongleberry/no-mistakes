//! Capture values at observable sinks while the embedded walk still has their bindings.
use super::{resolve, ScopeVisitor};
use crate::embedded::{helpers::sentinel, placeholders, tags};
use crate::executed_source::{SqlOutput, SqlOutputKind};
use crate::fx::{FxHashMap, FxHashSet};
use crate::{EmbeddedSqlOptions, TrustedSqlTag};
use no_mistakes_ts_facts::{
    ast::{js_literal, module_export_name},
    syntax_helpers::unwrap_ts_wrappers,
};
use oxc_ast::ast::{self, Expression, ImportDeclarationSpecifier};
use oxc_span::{GetSpan, Span};
use std::collections::BTreeSet;

mod appended;
mod conditions;
mod executions;
mod expressions;
mod flow;
mod sinks;
pub(super) use flow::Bindings;

#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    pub outputs: Vec<SqlOutput>,
    pub executions: FxHashMap<(u32, u32), Execution>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Execution {
    pub(crate) alternatives: Option<Box<conditions::Alternatives>>,
    pub helpers: Vec<TrustedSqlTag>,
    pub unresolved: bool,
}

#[derive(Default)]
pub(super) struct State {
    pub(super) facts: Facts,
    helpers: FxHashMap<String, TrustedSqlTag>,
    parameters: FxHashSet<u32>,
    statement_parameters: FxHashSet<u32>,
    booleans: FxHashMap<u64, conditions::Parameter>,
    // Only requested extractions pay for provenance. Scope IDs never repeat across siblings.
    bindings: Bindings,
    callbacks: FxHashSet<u32>,
    frames: Vec<(Option<Bindings>, bool)>,
    exports: Vec<(String, Span)>,
    pending: FxHashMap<(u32, u32), (SqlOutputKind, Span)>,
    caught: Vec<(usize, Bindings)>,
    default_export: Option<(Span, Value)>,
    namespaces: FxHashMap<String, String>,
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
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                self.namespaces.insert(
                    s.local.name.to_string(),
                    js_literal(&import.source).into_owned(),
                );
                return;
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

#[derive(Default, Clone, PartialEq, Eq)]
pub(super) struct Value {
    writers: BTreeSet<(u32, String)>,
    origins: BTreeSet<u32>,
    ambiguous: bool,
    helpers: BTreeSet<TrustedSqlTag>,
    text: Option<String>,
    unresolved: bool,
}

impl ScopeVisitor<'_> {
    fn output_value(&self, expr: &Expression<'_>, depth: u8) -> Option<Value> {
        self.outputs.as_ref()?;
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
                    origins: [tag.span.start].into(),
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
            _ => self.output_expression(expr, next),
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
                condition: None,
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
        let Some(state) = &mut self.outputs else {
            return;
        };
        if let Expression::SequenceExpression(sequence) = unwrap_ts_wrappers(expr) {
            // Read the result when the ordinary walk reaches it, after prefix writes.
            if let Some(last) = sequence.expressions.last() {
                let span = last.span();
                state
                    .pending
                    .insert((span.start, span.end), (kind, expr.span()));
            }
        } else {
            self.capture_output(kind, expr.span(), expr);
        }
    }
}
