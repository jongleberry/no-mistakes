use super::{resolve, ScopeVisitor};
use crate::embedded::{placeholders, tags, EmbeddedSqlCall};
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{BindingPattern, CallExpression, Expression, TaggedTemplateExpression};
use oxc_span::GetSpan;

impl ScopeVisitor<'_> {
    fn configured_receiver(&self, expr: &Expression<'_>) -> bool {
        let expr = unwrap_ts_wrappers(expr);
        if let Expression::Identifier(id) = expr {
            if self.proven_executor(expr)
                && !self.imported_namespace_names.contains_key(id.name.as_str())
            {
                return true;
            }
        }
        self.executor_options
            .executor_syntax
            .global_executors
            .iter()
            .any(|path| {
                let mut current = expr;
                let mut parts = path.rsplit('.').peekable();
                while let Some(part) = parts.next() {
                    match current {
                        Expression::StaticMemberExpression(member)
                            if member.property.name == part =>
                        {
                            current = unwrap_ts_wrappers(&member.object);
                        }
                        Expression::Identifier(id) => {
                            return id.name == part
                                && parts.peek().is_none()
                                && self.binding(part).is_none()
                                && !self.imported_names.contains(part)
                        }
                        _ => return false,
                    }
                }
                false
            })
    }

    pub(super) fn record_configured_call(&mut self, call: &CallExpression<'_>) -> bool {
        let syntax = &self.executor_options.executor_syntax;
        let callee = unwrap_ts_wrappers(&call.callee);
        if syntax.tagged_templates && self.configured_receiver(callee) {
            return false;
        }
        if let Expression::StaticMemberExpression(member) = callee {
            let method = member.property.name.as_str();
            if syntax.raw_query_methods.iter().any(|m| m == method)
                && self.configured_receiver(&member.object)
            {
                resolve::push_confirmed(self, call, method.to_owned());
                return false;
            }
            if syntax.transaction_methods.iter().any(|m| m == method)
                && self.configured_receiver(&member.object)
            {
                if let Some(param) = callback_parameter(call) {
                    self.method_parameters.insert(param);
                }
                return false;
            }
        }
        resolve::record_executor_call(self, call);
        self.record_library_sql(call)
    }

    pub(super) fn record_tag(&mut self, tag: &TaggedTemplateExpression<'_>) {
        let direct = self.executor_options.executor_syntax.tagged_templates
            && self.configured_receiver(&tag.tag);
        let range = (tag.span.start, tag.span.end);
        let opened = !direct
            && self
                .inventory_helpers
                .opened_destructured_sql
                .contains(&range);
        if !direct && !opened && !self.inventory_helpers.queries.contains_key(&range) {
            return;
        }
        self.tag_output(tag);
        let mut sql = String::new();
        for (index, quasi) in tag.quasi.quasis.iter().enumerate() {
            if index > 0 {
                sql.push_str(&placeholders::internal_bind(index));
            }
            sql.push_str(&tags::quasi_text(quasi, false));
        }
        if opened {
            self.record_opened_destructured_tag(tag, sql);
            return;
        }
        let span = tag.tag.span();
        if !direct {
            self.inventory_helpers.queries.insert(
                range,
                EmbeddedSqlCall {
                    line: byte_offset_to_line(self.source, tag.span.start as usize),
                    execution_range: range,
                    sql_text: Some(sql),
                    ..Default::default()
                },
            );
            return;
        }
        if self.track_order {
            self.confirmed_order.push(self.next_seq);
        }
        self.next_seq += 1;
        self.calls.push(EmbeddedSqlCall {
            line: byte_offset_to_line(self.source, tag.span.start as usize),
            callee: self.source[span.start as usize..span.end as usize].to_owned(),
            sql_text: Some(sql),
            ..Default::default()
        });
        self.call_spans.push((tag.span.start, tag.span.end));
    }
}

fn callback_parameter(call: &CallExpression<'_>) -> Option<u32> {
    let params = match unwrap_ts_wrappers(call.arguments.last()?.as_expression()?) {
        Expression::ArrowFunctionExpression(callback) => &callback.params,
        Expression::FunctionExpression(callback) => &callback.params,
        _ => return None,
    };
    match &params.items.first()?.pattern {
        BindingPattern::BindingIdentifier(id) => Some(id.span.start),
        _ => None,
    }
}
