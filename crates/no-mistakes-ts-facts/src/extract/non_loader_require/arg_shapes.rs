//! String-shape evaluation for non-literal `require(...)` arguments.
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Argument, BinaryOperator, CallExpression, Expression, LogicalOperator, TemplateLiteral,
};
use oxc_ast::AstKind;
use oxc_semantic::{Semantic, SymbolId};

const MAX_DEPTH: usize = 8;
const MAX_SHAPES: usize = 8;

type Shape = (bool, String);

pub(super) fn dynamic_arg_shapes(
    semantic: &Semantic<'_>,
    call: &CallExpression<'_>,
) -> Option<Vec<Shape>> {
    let first = call.arguments.first()?;
    if matches!(first, Argument::SpreadElement(_)) {
        return Some(vec![(false, String::new())]);
    }
    let expr = unwrap_ts_wrappers(first.as_expression()?);
    if is_single_literal(expr) || is_non_string_literal(expr) {
        return None;
    }
    let mut eval = ShapeEval {
        semantic,
        seen: Vec::new(),
    };
    Some(eval.expr(expr, 0))
}

fn is_single_literal(expr: &Expression<'_>) -> bool {
    matches!(expr, Expression::StringLiteral(_))
        || matches!(expr, Expression::TemplateLiteral(t) if t.expressions.is_empty())
}

fn is_non_string_literal(expr: &Expression<'_>) -> bool {
    matches!(
        expr,
        Expression::NumericLiteral(_)
            | Expression::BooleanLiteral(_)
            | Expression::NullLiteral(_)
            | Expression::BigIntLiteral(_)
            | Expression::RegExpLiteral(_)
            | Expression::ObjectExpression(_)
            | Expression::ArrayExpression(_)
            | Expression::FunctionExpression(_)
            | Expression::ArrowFunctionExpression(_)
            | Expression::ClassExpression(_)
    )
}

struct ShapeEval<'a, 'b> {
    semantic: &'b Semantic<'a>,
    seen: Vec<SymbolId>,
}

impl<'a> ShapeEval<'a, '_> {
    fn expr(&mut self, expr: &Expression<'a>, depth: usize) -> Vec<Shape> {
        if depth >= MAX_DEPTH {
            return unknown();
        }
        match unwrap_ts_wrappers(expr) {
            Expression::StringLiteral(s) => vec![(true, crate::ast::js_literal(s).into_owned())],
            Expression::TemplateLiteral(t) => self.template(t, depth + 1),
            Expression::BinaryExpression(b) if b.operator == BinaryOperator::Addition => {
                let left = self.expr(&b.left, depth + 1);
                let right = self.expr(&b.right, depth + 1);
                concat_shapes(&left, &right)
            }
            Expression::ConditionalExpression(c) => {
                let mut out = self.expr(&c.consequent, depth + 1);
                out.extend(self.expr(&c.alternate, depth + 1));
                cap_shapes(out)
            }
            Expression::LogicalExpression(l) => self.logical(l, depth + 1),
            Expression::Identifier(id) => self.identifier(id, depth + 1),
            Expression::BooleanLiteral(b) => vec![(true, b.value.to_string())],
            Expression::NullLiteral(_) => vec![(true, "null".to_string())],
            Expression::NumericLiteral(n) => numeric_shape(n),
            _ => unknown(),
        }
    }

    fn template(&mut self, tpl: &TemplateLiteral<'a>, depth: usize) -> Vec<Shape> {
        let mut acc = vec![(true, crate::ast::template_quasi_text(&tpl.quasis[0]).to_string())];
        for (i, expr) in tpl.expressions.iter().enumerate() {
            let mid = self.expr(expr, depth);
            let tail = vec![(
                true,
                crate::ast::template_quasi_text(&tpl.quasis[i + 1]).to_string(),
            )];
            acc = concat_shapes(&concat_shapes(&acc, &mid), &tail);
        }
        acc
    }

    fn logical(
        &mut self,
        expr: &oxc_ast::ast::LogicalExpression<'a>,
        depth: usize,
    ) -> Vec<Shape> {
        let mut out = match expr.operator {
            LogicalOperator::Or | LogicalOperator::Coalesce => self.expr(&expr.left, depth),
            LogicalOperator::And => vec![(true, String::new())],
        };
        out.extend(self.expr(&expr.right, depth));
        cap_shapes(out)
    }

    fn identifier(&mut self, id: &oxc_ast::ast::IdentifierReference<'a>, depth: usize) -> Vec<Shape> {
        let scoping = self.semantic.scoping();
        let Some(sym) = scoping.get_reference(id.reference_id()).symbol_id() else {
            return unknown();
        };
        if !scoping.symbol_flags(sym).is_const_variable() || self.seen.contains(&sym) {
            return unknown();
        }
        let AstKind::VariableDeclarator(decl) = self.semantic.nodes().kind(scoping.symbol_declaration(sym)) else {
            return unknown();
        };
        let Some(init) = decl.init.as_ref() else {
            return unknown();
        };
        self.seen.push(sym);
        let out = self.expr(init, depth);
        self.seen.pop();
        out
    }
}

fn numeric_shape(n: &oxc_ast::ast::NumericLiteral<'_>) -> Vec<Shape> {
    let raw = n.raw.as_ref().map(|r| r.as_str()).unwrap_or("");
    if !raw.is_empty() && raw.bytes().all(|b| b.is_ascii_digit()) {
        vec![(true, raw.to_string())]
    } else {
        unknown()
    }
}

fn unknown() -> Vec<Shape> {
    vec![(false, String::new())]
}

fn concat_shapes(left: &[Shape], right: &[Shape]) -> Vec<Shape> {
    let mut out = Vec::new();
    for (le, ls) in left {
        for (re, rs) in right {
            if *le && *re {
                out.push((true, format!("{ls}{rs}")));
            } else if *le {
                out.push((false, format!("{ls}{rs}")));
            } else {
                out.push((false, ls.clone()));
            }
        }
    }
    cap_shapes(out)
}

fn cap_shapes(mut shapes: Vec<Shape>) -> Vec<Shape> {
    shapes.sort();
    shapes.dedup();
    if shapes.len() <= MAX_SHAPES {
        return shapes;
    }
    let first = &shapes[0].1;
    let mut len = first.len();
    for (_, s) in &shapes[1..] {
        len = first[..len]
            .char_indices()
            .take_while(|(i, ch)| s[*i..].starts_with(*ch))
            .last()
            .map_or(0, |(i, ch)| i + ch.len_utf8());
    }
    vec![(false, first[..len].to_string())]
}
