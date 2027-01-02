//! Object-literal and `Headers` key-write extraction.

use super::super::facts::{ExprFact, FnId, KeyWrite, KeyWriteKind};
use super::body::ExtractCtx;
use super::callee::unwrap_expr;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, Expression, ObjectExpression, ObjectPropertyKind,
};

impl ExtractCtx<'_, '_> {
    pub(super) fn scan_object_keys(
        &mut self,
        fn_id: FnId,
        obj: &ObjectExpression<'_>,
        in_headers: bool,
    ) {
        // Later spreads and computed properties can replace an earlier key.
        let mut unknown_override = false;
        let mut replaced = no_mistakes_core::fx::FxHashSet::default();
        for prop in obj.properties.iter().rev() {
            match prop {
                ObjectPropertyKind::ObjectProperty(pair) => {
                    let value = self.expr_fact(fn_id, &pair.value);
                    let line = pair.span.start as usize;
                    let key_name = pair
                        .key
                        .static_name()
                        .and_then(|name| name.as_str().map(str::to_owned));
                    let uncertain = unknown_override || self.frame.is_conditional();
                    let overwritten = match &key_name {
                        Some(name) => !replaced.insert(name.clone()),
                        None => {
                            unknown_override = true;
                            false
                        }
                    };
                    let nested_headers = key_name
                        .as_deref()
                        .is_some_and(|name| !in_headers && name.eq_ignore_ascii_case("headers"));
                    let kind = match key_name {
                        Some(name) if in_headers => KeyWriteKind::Header(name),
                        Some(name) => KeyWriteKind::Field(name),
                        None if in_headers => KeyWriteKind::DynamicHeader,
                        None => KeyWriteKind::DynamicField,
                    };
                    if !overwritten {
                        self.facts.functions[fn_id].key_writes.push(KeyWrite {
                            offset: line as u32,
                            kind,
                            value,
                            line,
                            sink: self.frame.sink.clone(),
                            member: None,
                            lazy: false,
                            uncertain,
                        });
                    }
                    if let Expression::ObjectExpression(nested) = unwrap_expr(&pair.value) {
                        if nested_headers || in_headers {
                            self.header_objects.insert(nested.span.start);
                        }
                    }
                }
                ObjectPropertyKind::SpreadProperty(spread) => {
                    unknown_override = true;
                    let value = self.expr_fact(fn_id, &spread.argument);
                    self.facts.functions[fn_id].key_writes.push(KeyWrite {
                        offset: spread.span.start,
                        kind: KeyWriteKind::Spread(value),
                        value: ExprFact::Unknown,
                        line: spread.span.start as usize,
                        sink: self.frame.sink.clone(),
                        member: None,
                        lazy: false,
                        uncertain: self.frame.is_conditional(),
                    });
                }
                ObjectPropertyKind::MethodProperty(_) => {}
            }
        }
    }

    pub(super) fn scan_new_headers(&mut self, fn_id: FnId, args: &[Argument<'_>], line: usize) {
        let Some(first) = args.first().and_then(Argument::as_expression) else {
            if !args.is_empty() {
                self.opaque_headers(fn_id, line);
            }
            return;
        };
        match unwrap_expr(first) {
            Expression::ObjectExpression(obj) => {
                self.header_objects.insert(obj.span.start);
            }
            Expression::ArrayExpression(arr) => {
                for elem in &arr.elements {
                    let ArrayExpressionElement::ArrayExpression(pair) = elem else {
                        self.opaque_headers(fn_id, line);
                        continue;
                    };
                    let (Some(key_expr), Some(val_expr)) = (
                        pair.elements.first().and_then(|item| item.as_expression()),
                        pair.elements.get(1).and_then(|item| item.as_expression()),
                    ) else {
                        self.opaque_headers(fn_id, line);
                        continue;
                    };
                    let kind = match unwrap_expr(key_expr) {
                        Expression::StringLiteral(lit) => KeyWriteKind::Header(
                            no_mistakes_core::ast::js_literal(lit).into_owned(),
                        ),
                        _ => KeyWriteKind::DynamicHeader,
                    };
                    let value = self.expr_fact(fn_id, val_expr);
                    self.facts.functions[fn_id].key_writes.push(KeyWrite {
                        offset: line as u32,
                        kind,
                        value,
                        line,
                        sink: Some("Headers".into()),
                        member: None,
                        lazy: false,
                        uncertain: self.frame.is_conditional(),
                    });
                }
            }
            _ => self.opaque_headers(fn_id, line),
        }
    }

    pub(super) fn opaque_headers(&mut self, fn_id: FnId, line: usize) {
        self.facts.functions[fn_id].key_writes.push(KeyWrite {
            offset: line as u32,
            kind: KeyWriteKind::OpaqueHeaders,
            value: ExprFact::Unknown,
            line,
            sink: None,
            member: None,
            lazy: false,
            uncertain: true,
        });
    }
}
