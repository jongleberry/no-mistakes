use super::facts::Item;
use super::object_values::{
    parse_object_spec, parse_object_values_flat, ObjectSpec, ObjectValuesCall,
};
use no_mistakes_ts_facts::derived_arrays::{expression_values, Ctx, Val, Vals};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrayExpression, ArrayExpressionElement, BindingPattern, CallExpression, Declaration,
    Expression, IdentifierReference, Program, SpreadElement, Statement,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::Scoping;
use oxc_span::{GetSpan, Span};
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Clone)]
pub(super) enum ConstInit {
    Items(Vec<Item>),
    ObjectValuesFlat(ObjectValuesCall),
    Object(ObjectSpec),
    Alias(String),
    Derived {
        span: Span,
        dependencies: Vec<String>,
    },
    Invalid,
}

pub(super) fn const_init(expr: &Expression<'_>, scoping: &Scoping) -> ConstInit {
    if let Some(items) = literal_items(expr, scoping) {
        return ConstInit::Items(items);
    }
    if let Some(call) = parse_object_values_flat(expr, scoping) {
        return ConstInit::ObjectValuesFlat(call);
    }
    match unwrap_ts_wrappers(expr) {
        Expression::ObjectExpression(object) => {
            ConstInit::Object(parse_object_spec(object, scoping))
        }
        Expression::Identifier(id) => ConstInit::Alias(id.name.to_string()),
        Expression::ArrayExpression(_) | Expression::CallExpression(_) => ConstInit::Derived {
            span: expr.span(),
            dependencies: dependencies(expr, scoping),
        },
        _ => ConstInit::Invalid,
    }
}

/// The legacy fast path: string literals and spreads of bindings. Other arrays
/// go through the derived evaluator so object rows can feed pure projections.
fn literal_items(expr: &Expression<'_>, scoping: &Scoping) -> Option<Vec<Item>> {
    let Expression::ArrayExpression(array) = unwrap_ts_wrappers(expr) else {
        return None;
    };
    array_literal_items(array, scoping)
}

pub(super) fn array_literal_items(
    array: &ArrayExpression<'_>,
    scoping: &Scoping,
) -> Option<Vec<Item>> {
    array
        .elements
        .iter()
        .map(|element| match element {
            ArrayExpressionElement::SpreadElement(spread) => {
                if let Expression::Identifier(id) = unwrap_ts_wrappers(&spread.argument) {
                    return Some(Item::Spread(id.name.to_string()));
                }
                parse_object_values_flat(&spread.argument, scoping).map(Item::ObjectValuesFlat)
            }
            other => match other.as_expression().map(unwrap_ts_wrappers) {
                Some(Expression::StringLiteral(lit)) => {
                    Some(Item::Literal(lit.value.as_str()?.to_owned()))
                }
                _ => None,
            },
        })
        .collect()
}

fn dependencies(expr: &Expression<'_>, scoping: &Scoping) -> Vec<String> {
    let mut scan = Scan {
        scoping,
        names: BTreeSet::new(),
    };
    scan.visit_expression(expr);
    scan.names.into_iter().collect()
}

struct Scan<'s> {
    scoping: &'s Scoping,
    names: BTreeSet<String>,
}

impl Scan<'_> {
    fn note(&mut self, identifier: &IdentifierReference<'_>) {
        let reference = self.scoping.get_reference(identifier.reference_id());
        let module = reference.symbol_id().is_some_and(|symbol| {
            self.scoping.symbol_scope_id(symbol) == self.scoping.root_scope_id()
        });
        if module {
            self.names.insert(identifier.name.to_string());
        }
    }
}

impl<'a> Visit<'a> for Scan<'_> {
    fn visit_spread_element(&mut self, spread: &SpreadElement<'a>) {
        if let Expression::Identifier(id) = unwrap_ts_wrappers(&spread.argument) {
            self.note(id);
        }
        walk::walk_spread_element(self, spread);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Some(root) = chain_root(call) {
            self.note(root);
        }
        walk::walk_call_expression(self, call);
    }
}

/// The identifier a static member-call chain starts from, if it starts from one.
fn chain_root<'a, 'b>(call: &'b CallExpression<'a>) -> Option<&'b IdentifierReference<'a>> {
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    let mut object = unwrap_ts_wrappers(&member.object);
    if !pure_array_method(member.property.name.as_str()) {
        return None;
    }
    loop {
        match object {
            Expression::Identifier(id) => return Some(id),
            Expression::CallExpression(inner) => {
                let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&inner.callee)
                else {
                    return None;
                };
                if !pure_array_method(member.property.name.as_str()) {
                    return None;
                }
                object = unwrap_ts_wrappers(&member.object);
            }
            _ => return None,
        }
    }
}

fn pure_array_method(name: &str) -> bool {
    matches!(name, "map" | "flatMap" | "filter")
}

/// Evaluate the initializer through the same cached module parse that supplied
/// `Facts`; only owned spans and values cross the parse-tree boundary.
pub(super) fn evaluate(
    path: &Path,
    source: &str,
    name: &str,
    span: Span,
    vals: &Vals,
) -> Result<Vec<Val>, String> {
    match no_mistakes_core::ast::with_program(path, source, |program, source| {
        let Some(initializer) = initializer(program, name, span) else {
            return Err("its initializer could not be evaluated".into());
        };
        expression_values(initializer, &Ctx::new(vals, source))
    }) {
        Ok(result) => result,
        Err(_) => Err("its initializer could not be evaluated".into()),
    }
}

fn initializer<'a>(program: &'a Program<'a>, name: &str, span: Span) -> Option<&'a Expression<'a>> {
    for statement in &program.body {
        let declaration = match statement {
            Statement::VariableDeclaration(declaration) => Some(declaration),
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::VariableDeclaration(declaration) => Some(declaration),
                _ => None,
            },
            _ => None,
        };
        for declarator in declaration.into_iter().flat_map(|decl| &decl.declarations) {
            if let (BindingPattern::BindingIdentifier(id), Some(init)) =
                (&declarator.id, &declarator.init)
            {
                if id.name.as_str() == name && init.span() == span {
                    return Some(init);
                }
            }
        }
    }
    None
}
