use super::exempt::{is_unshadowed_string_raw, ExemptMatcher};
use super::render::{append_template_text, collect_concat};
use super::RawSqlLiteralSite;
use no_mistakes_postgres_engine::sql_statement_policy::RawSqlExemptCall;
use no_mistakes_postgres_sql::text_parses_as_sql_statements;
use no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line;
use oxc_ast::ast::{
    ArrowFunctionExpression, BinaryOperator, CallExpression, Class, Expression, Function,
    ImportExpression, JSXAttributeValue, NewExpression, ObjectProperty, Program, TSType,
    TaggedTemplateExpression,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::Scoping;
use oxc_span::{GetSpan, Span};

pub(super) fn collect_with_scoping(
    program: &Program<'_>,
    source: &str,
    scoping: &Scoping,
    exempt_calls: &[RawSqlExemptCall],
) -> Vec<RawSqlLiteralSite> {
    let mut visitor = RawSqlVisitor {
        source,
        scoping,
        exempt: ExemptMatcher::new(program, scoping, exempt_calls),
        in_exempt_args: false,
        sites: Vec::new(),
    };
    visitor.visit_program(program);
    visitor.sites
}

struct RawSqlVisitor<'a, 's> {
    source: &'a str,
    scoping: &'s Scoping,
    exempt: ExemptMatcher<'a>,
    in_exempt_args: bool,
    sites: Vec<RawSqlLiteralSite>,
}

impl RawSqlVisitor<'_, '_> {
    fn check_candidate(&mut self, text: &str, span: Span) -> bool {
        if text.trim().is_empty() || !text_parses_as_sql_statements(text) {
            return false;
        }
        self.sites.push(RawSqlLiteralSite {
            line: byte_offset_to_line(self.source, span.start as usize) as usize,
            span_start: span.start as usize,
            span_end: span.end as usize,
        });
        true
    }

    fn visit_tagged(&mut self, tagged: &TaggedTemplateExpression<'_>) {
        let prev = self.in_exempt_args;
        let tag_exempt = self.exempt.is_exempt_callee(&tagged.tag);
        self.in_exempt_args = false;
        self.visit_expression(&tagged.tag);
        if tag_exempt {
            self.in_exempt_args = true;
            for inner in &tagged.quasi.expressions {
                self.visit_expression(inner);
            }
            self.in_exempt_args = prev;
            return;
        }
        let use_raw = is_unshadowed_string_raw(&tagged.tag, self.scoping);
        let mut text = String::new();
        append_template_text(&tagged.quasi, use_raw, &mut text, &mut 0);
        self.in_exempt_args = prev && use_raw;
        if self.in_exempt_args || !self.check_candidate(&text, tagged.span) {
            for inner in &tagged.quasi.expressions {
                self.visit_expression(inner);
            }
        }
        self.in_exempt_args = prev;
    }

    fn visit_addition(&mut self, expr: &Expression<'_>, span: Span) {
        let parts = collect_concat(expr);
        if !parts.has_string_like {
            for operand in parts.operands {
                self.visit_expression(operand);
            }
            return;
        }
        if self.in_exempt_args {
            for hole in parts.holes {
                self.visit_expression(hole);
            }
            return;
        }
        if self.check_candidate(&parts.text, span) {
            return;
        }
        if parts.has_dynamic {
            for operand in parts.operands {
                self.visit_expression(operand);
            }
        } else {
            for hole in parts.holes {
                self.visit_expression(hole);
            }
        }
    }
}

impl<'a> Visit<'a> for RawSqlVisitor<'_, '_> {
    fn visit_ts_type(&mut self, _it: &TSType<'a>) {}
    fn visit_import_expression(&mut self, _it: &ImportExpression<'a>) {}

    fn visit_object_property(&mut self, prop: &ObjectProperty<'a>) {
        if prop.key.is_computed() {
            self.visit_property_key(&prop.key);
        }
        self.visit_expression(&prop.value);
    }

    fn visit_function(&mut self, func: &Function<'a>, flags: oxc_syntax::scope::ScopeFlags) {
        let prev = std::mem::replace(&mut self.in_exempt_args, false);
        walk::walk_function(self, func, flags);
        self.in_exempt_args = prev;
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        let prev = std::mem::replace(&mut self.in_exempt_args, false);
        walk::walk_arrow_function_expression(self, arrow);
        self.in_exempt_args = prev;
    }

    fn visit_class(&mut self, class: &Class<'a>) {
        let prev = std::mem::replace(&mut self.in_exempt_args, false);
        walk::walk_class(self, class);
        self.in_exempt_args = prev;
    }

    fn visit_new_expression(&mut self, expr: &NewExpression<'a>) {
        let prev = std::mem::replace(&mut self.in_exempt_args, false);
        walk::walk_new_expression(self, expr);
        self.in_exempt_args = prev;
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let prev = self.in_exempt_args;
        self.in_exempt_args = false;
        self.visit_expression(&call.callee);
        self.in_exempt_args = self.exempt.is_exempt_callee(&call.callee);
        for arg in &call.arguments {
            self.visit_argument(arg);
        }
        self.in_exempt_args = prev;
    }

    fn visit_jsx_attribute_value(&mut self, value: &JSXAttributeValue<'a>) {
        match value {
            JSXAttributeValue::StringLiteral(lit) if !self.in_exempt_args => {
                let text = no_mistakes_ts_facts::ast::js_literal(lit);
                self.check_candidate(&text, lit.span);
            }
            JSXAttributeValue::StringLiteral(_) => {}
            _ => walk::walk_jsx_attribute_value(self, value),
        }
    }

    fn visit_expression(&mut self, expr: &Expression<'a>) {
        match expr {
            Expression::StringLiteral(lit) if !self.in_exempt_args => {
                let text = no_mistakes_ts_facts::ast::js_literal(lit);
                self.check_candidate(&text, lit.span);
            }
            Expression::StringLiteral(_) => {}
            Expression::TemplateLiteral(template) => {
                let mut text = String::new();
                append_template_text(template, false, &mut text, &mut 0);
                if !self.in_exempt_args && self.check_candidate(&text, template.span) {
                    return;
                }
                for inner in &template.expressions {
                    self.visit_expression(inner);
                }
            }
            Expression::TaggedTemplateExpression(tagged) => self.visit_tagged(tagged),
            Expression::BinaryExpression(binary) if binary.operator == BinaryOperator::Addition => {
                self.visit_addition(expr, binary.span());
            }
            _ => walk::walk_expression(self, expr),
        }
    }
}
