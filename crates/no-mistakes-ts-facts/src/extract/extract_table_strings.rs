impl ImportCollector {
    fn record_string_binding(
        &mut self,
        pattern: &BindingPattern<'_>,
        annotation: Option<&oxc_ast::ast::TSTypeAnnotation<'_>>,
        constant: bool,
        init: Option<&Expression<'_>>,
    ) {
        if !self.collects_table_calls() {
            return;
        }
        let typed = annotation.is_some_and(|a| is_string_type(&a.type_annotation));
        let from_init = constant && init.is_some_and(|expr| self.is_string_expr(expr));
        if !(typed || from_init) {
            return;
        }
        if let Some(name) = binding_identifier_name(pattern) {
            if let Some(scope) = self.callee_binding_scope(name) {
                self.table_calls
                    .strings
                    .entry(scope)
                    .or_default()
                    .insert(name.to_string());
            }
        }
    }

    fn record_table_string_call(&mut self, call: &CallExpression<'_>) {
        let Expression::StaticMemberExpression(member) =
            crate::syntax_helpers::unwrap_ts_wrappers(&call.callee)
        else {
            return;
        };
        if matches!(member.property.name.as_str(), "split" | "match")
            && self.is_string_expr(&member.object)
        {
            self.table_calls
                .facts
                .string_list_calls
                .insert((call.span.start, call.span.end));
        }
    }

    fn is_string_expr(&self, expr: &Expression<'_>) -> bool {
        match crate::syntax_helpers::unwrap_ts_wrappers(expr) {
            Expression::StringLiteral(_) | Expression::TemplateLiteral(_) => true,
            Expression::Identifier(id) => self
                .callee_binding_scope(id.name.as_str())
                .is_some_and(|scope| {
                    self.table_calls
                        .strings
                        .get(&scope)
                        .is_some_and(|names| names.contains(id.name.as_str()))
                }),
            Expression::BinaryExpression(bin)
                if bin.operator == oxc_syntax::operator::BinaryOperator::Addition =>
            {
                self.is_string_expr(&bin.left) || self.is_string_expr(&bin.right)
            }
            Expression::CallExpression(call) => {
                self.unbound_name(&call.callee) == Some("String")
                    || matches!(
                        crate::syntax_helpers::unwrap_ts_wrappers(&call.callee),
                        Expression::StaticMemberExpression(member)
                            if matches!(
                                member.property.name.as_str(),
                                "trim"
                                    | "trimStart"
                                    | "trimEnd"
                                    | "toLowerCase"
                                    | "toUpperCase"
                                    | "slice"
                                    | "substring"
                                    | "replace"
                                    | "replaceAll"
                                    | "normalize"
                            ) && self.is_string_expr(&member.object)
                    )
            }
            _ => false,
        }
    }
}

fn is_string_type(ty: &oxc_ast::ast::TSType<'_>) -> bool {
    use oxc_ast::ast::{TSLiteral, TSType};
    match ty {
        TSType::TSStringKeyword(_) => true,
        TSType::TSLiteralType(lit) => matches!(
            lit.literal,
            TSLiteral::StringLiteral(_) | TSLiteral::TemplateLiteral(_)
        ),
        TSType::TSParenthesizedType(inner) => is_string_type(&inner.type_annotation),
        TSType::TSUnionType(union) => {
            union.types.iter().any(is_string_type)
                && union.types.iter().all(|arm| {
                    is_string_type(arm)
                        || matches!(arm, TSType::TSNullKeyword(_) | TSType::TSUndefinedKeyword(_))
                })
        }
        _ => false,
    }
}
