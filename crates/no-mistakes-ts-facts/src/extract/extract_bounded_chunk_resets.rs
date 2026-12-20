impl ChunkCalls<'_, '_> {
    fn invalidate_member_targets(&mut self, target: &AssignmentTarget<'_>) {
        for (name, _, _) in extract_value_flow::write_targets::targets(target) {
            if let Some((root, _)) = name.split_once('.') {
                if let Some(binding) = self.values.get(root) {
                    self.invalidated.extend(binding.retained_origins(false));
                }
            }
        }
    }
}

#[derive(PartialEq)]
enum ScalarResult<'a> {
    String(oxc_str::JSStr<'a>),
    Number(f64),
    BigInt {
        magnitude: oxc_str::Str<'a>,
        negative: bool,
    },
    Boolean(bool),
    Null,
}

fn scalar_result<'a>(expression: &'a Expression<'a>) -> Option<ScalarResult<'a>> {
    use Expression::{StringLiteral, TemplateLiteral, NumericLiteral, BigIntLiteral, BooleanLiteral, NullLiteral, UnaryExpression};
    let expression = crate::syntax_helpers::unwrap_ts_wrappers(expression);
    Some(match expression {
        StringLiteral(literal) => ScalarResult::String(literal.value),
        TemplateLiteral(template) => ScalarResult::String(template.single_quasi()?),
        NumericLiteral(literal) => ScalarResult::Number(literal.value),
        BigIntLiteral(literal) => ScalarResult::BigInt {
            magnitude: literal.value,
            negative: false,
        },
        BooleanLiteral(literal) => ScalarResult::Boolean(literal.value),
        NullLiteral(_) => ScalarResult::Null,
        UnaryExpression(unary) if unary.operator == oxc_ast::ast::UnaryOperator::UnaryNegation => {
            match unary.argument.get_inner_expression() {
                NumericLiteral(literal) => ScalarResult::Number(-literal.value),
                BigIntLiteral(literal) => ScalarResult::BigInt {
                    magnitude: literal.value,
                    negative: literal.value != "0",
                },
                _ => return None,
            }
        }
        _ => return None,
    })
}

fn scalar_overwrite(expression: &Expression<'_>) -> bool {
    scalar_result(expression).is_some()
}

fn literal_record(expression: &Expression<'_>) -> bool {
    matches!(expression.get_inner_expression(), Expression::ObjectExpression(object)
        if object.properties.iter().all(|property| matches!(property,
            oxc_ast::ast::ObjectPropertyKind::ObjectProperty(field)
                if !field.key.is_computed() && scalar_overwrite(&field.value))))
}
