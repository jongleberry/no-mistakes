use crate::text::byte_offset_to_line;
use no_mistakes_ts_facts::ast;
use oxc_ast::ast::{Argument, Expression};

/// A statically named call recorded during the
/// shared TypeScript fact pass. Query consumers select the relevant callee
/// identities without reparsing callers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallSiteFact {
    pub callee: String,
    /// Half-open byte span. Nested calls can share the same start.
    pub offset: u32,
    pub end: u32,
    pub callee_reference_offset: Option<u32>,
    /// Whether invocation is conditional through an optional call or member chain.
    pub is_optional: bool,
    pub line: u32,
    /// Compiler line for call-sites. Other consumers use the physical line.
    pub typescript_line: u32,
    /// Module specifier and member selected by a parameter type, not a proven target.
    pub picked_export: Option<Box<(String, String)>>,
    pub caller: Option<String>,
    /// The first argument's value, when it is a string without interpolation.
    pub static_string_arg: Option<String>,
    pub arg_count: usize,
    pub has_spread: bool,
    pub args: Vec<&'static str>,
}

fn static_first_string_arg(arguments: &[Argument<'_>]) -> Option<String> {
    let mut argument = arguments.first()?.as_expression()?;
    while let Expression::ParenthesizedExpression(inner) = argument {
        argument = &inner.expression;
    }
    match argument {
        Expression::StringLiteral(literal) => Some(ast::js_literal(literal).into_owned()),
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => template
            .quasis
            .first()
            .map(|text| ast::template_quasi_text(text).into_owned()),
        _ => None,
    }
}

/// Coarse syntactic shape of one argument — no type inference.
fn arg_tag(arg: &Argument<'_>) -> &'static str {
    match arg {
        Argument::SpreadElement(_) => "spread",
        Argument::StringLiteral(_) | Argument::TemplateLiteral(_) => "string",
        Argument::NumericLiteral(_) | Argument::BigIntLiteral(_) => "number",
        Argument::BooleanLiteral(_) => "boolean",
        Argument::NullLiteral(_) => "null",
        Argument::Identifier(_) => "identifier",
        Argument::ObjectExpression(_) => "object",
        Argument::ArrayExpression(_) => "array",
        Argument::ArrowFunctionExpression(_) | Argument::FunctionExpression(_) => "arrow",
        Argument::CallExpression(_) => "call",
        _ => "other",
    }
}

pub struct CallSiteContext<'a, 's> {
    source: &'a str,
    semantic: Option<&'s oxc_semantic::Semantic<'a>>,
    separators: std::cell::OnceCell<Vec<u32>>,
}

impl<'a, 's> CallSiteContext<'a, 's> {
    pub fn new(source: &'a str, semantic: Option<&'s oxc_semantic::Semantic<'a>>) -> Self {
        Self {
            source,
            semantic: semantic.filter(|s| !s.nodes().is_empty()),
            separators: Default::default(),
        }
    }

    pub fn record(
        &self,
        enclosing_function: Option<&str>,
        callee: &Expression<'_>,
        arguments: &[Argument<'_>],
        span: oxc_span::Span,
        optional: bool,
        sites: &mut Vec<CallSiteFact>,
    ) {
        let Some(function_name) = no_mistakes_ts_facts::extract::simple_callee_name(callee) else {
            return;
        };
        let is_optional = optional
            || matches!(
                callee,
                Expression::StaticMemberExpression(member) if member.optional
            );
        let line = byte_offset_to_line(self.source, span.start as usize);
        let separators = self.separators.get_or_init(|| {
            self.source
                .match_indices(oxc_syntax::line_terminator::is_irregular_line_terminator)
                .map(|(index, _)| index as u32)
                .collect()
        });
        let typescript_line =
            line + separators.partition_point(|&offset| offset < span.start) as u32;
        let picked_export = self
            .semantic
            .and_then(|s| no_mistakes_ts_facts::module_facts::picked_call_export(callee, s))
            .map(Box::new);
        sites.push(CallSiteFact {
            callee: function_name,
            offset: span.start,
            end: span.end,
            callee_reference_offset: callee_reference_offset(callee),
            is_optional,
            line,
            typescript_line,
            picked_export,
            caller: enclosing_function.map(str::to_string),
            static_string_arg: static_first_string_arg(arguments),
            arg_count: arguments.len(),
            has_spread: arguments
                .iter()
                .any(|arg| matches!(arg, Argument::SpreadElement(_))),
            args: arguments.iter().map(arg_tag).collect(),
        });
    }
}

fn callee_reference_offset(expression: &Expression<'_>) -> Option<u32> {
    match no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(expression) {
        Expression::Identifier(identifier) => Some(identifier.span.start),
        Expression::StaticMemberExpression(member) => callee_reference_offset(&member.object),
        Expression::ComputedMemberExpression(member) => callee_reference_offset(&member.object),
        Expression::SequenceExpression(sequence) => sequence
            .expressions
            .last()
            .and_then(callee_reference_offset),
        _ => None,
    }
}
