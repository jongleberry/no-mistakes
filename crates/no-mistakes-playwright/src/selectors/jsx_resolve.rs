use super::scoped_defaults::{scoped_static_default_for_identifier, ScopedStaticIdentifierDefault};
use super::types::{AppSelectorValue, TemplatePattern};
use super::values::{self, FileValues, ImportSource};
use crate::ast;
use no_mistakes_ts_analysis::playwright_selectors::{Certainty, Origin};
use oxc_span::GetSpan;

pub(super) struct SelectorContext<'s, 'a> {
    pub(super) source: &'s str,
    pub(super) values: &'s FileValues<'a>,
    pub(super) defaults: &'s [ScopedStaticIdentifierDefault],
    pub(super) imports: ImportSource<'s>,
    pub(super) recover_dynamic: bool,
}

pub(super) struct ResolvedAppValue {
    pub(super) value: AppSelectorValue,
    pub(super) recovered: bool,
    pub(super) origin: Option<Origin>,
    pub(super) certainty: Certainty,
}

fn literal(value: AppSelectorValue) -> Vec<ResolvedAppValue> {
    vec![ResolvedAppValue {
        value,
        recovered: false,
        origin: None,
        certainty: Certainty::Sure,
    }]
}

pub(super) fn app_selector_values<'a>(
    value: Option<&oxc_ast::ast::JSXAttributeValue<'a>>,
    context: &SelectorContext<'_, 'a>,
) -> Vec<ResolvedAppValue> {
    match value {
        Some(oxc_ast::ast::JSXAttributeValue::StringLiteral(lit)) => {
            literal(AppSelectorValue::Exact(ast::js_literal(lit).into_owned()))
        }
        Some(oxc_ast::ast::JSXAttributeValue::ExpressionContainer(container)) => {
            expression_values(&container.expression, context)
        }
        _ => vec![],
    }
}

fn expression_values<'a>(
    expression: &oxc_ast::ast::JSXExpression<'a>,
    context: &SelectorContext<'_, 'a>,
) -> Vec<ResolvedAppValue> {
    let source = context.source;
    let raw = match expression {
        oxc_ast::ast::JSXExpression::StringLiteral(lit) => {
            return literal(AppSelectorValue::Exact(ast::js_literal(lit).into_owned()));
        }
        oxc_ast::ast::JSXExpression::TemplateLiteral(template) => {
            let raw = ast::template_literal_text(template, source);
            return literal(
                TemplatePattern::new(&raw)
                    .map(AppSelectorValue::Template)
                    .unwrap_or(AppSelectorValue::Unsupported(raw)),
            );
        }
        oxc_ast::ast::JSXExpression::Identifier(identifier) => {
            // Prop defaults remain accepted at low: they match playwright-literals.
            if let Some(value) = scoped_static_default_for_identifier(
                identifier.name.as_str(),
                identifier.span(),
                context.defaults,
                source,
            ) {
                return literal(AppSelectorValue::Exact(value));
            }
            identifier.name.to_string()
        }
        _ => ast::span_text(source, expression.span()).trim().to_string(),
    };
    let recovered = match expression.as_expression() {
        Some(expression) if context.recover_dynamic => {
            values::resolve(context.values, expression, &context.imports, &raw)
        }
        _ => Vec::new(),
    };
    if recovered.is_empty() {
        return literal(AppSelectorValue::Unsupported(raw));
    }
    recovered
        .into_iter()
        .map(|value| ResolvedAppValue {
            value: AppSelectorValue::Exact(value.text),
            recovered: true,
            origin: value.origin,
            certainty: value.certainty,
        })
        .collect()
}
