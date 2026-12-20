use super::{links::Links, unwrap_ts_wrappers, Expression};
use oxc_ast::ast::{ArrayExpressionElement, BindingPattern, ObjectPropertyKind, PropertyKey};
use oxc_semantic::{Scoping, SymbolId};
use std::{collections::HashMap, rc::Rc};

// Shape describes the value at this point in a chain. Provenance separately
// describes which source could be changed by a write through that value.
#[derive(Clone, Default, PartialEq)]
pub(super) enum Shape {
    #[default]
    Unknown,
    Scalar,
    Array(Rc<Shape>),
    Object(Rc<HashMap<String, Shape>>),
}

impl Shape {
    pub fn scalar(&self) -> bool {
        matches!(self, Self::Scalar)
    }
    pub fn element(&self) -> Self {
        match self {
            Self::Array(item) => item.as_ref().clone(),
            _ => Self::Unknown,
        }
    }
    pub(super) fn field(&self, key: &str) -> Self {
        match self {
            Self::Array(_) if key == "length" => Self::Scalar,
            Self::Object(fields) => fields.get(key).cloned().unwrap_or_default(),
            _ => Self::Unknown,
        }
    }
    pub fn binding(&self, pattern: &BindingPattern<'_>, symbol: SymbolId) -> Self {
        match pattern {
            BindingPattern::BindingIdentifier(_) => self.clone(),
            BindingPattern::ObjectPattern(obj) => obj
                .properties
                .iter()
                .find_map(|p| {
                    let PropertyKey::StaticIdentifier(key) = &p.key else {
                        return None;
                    };
                    let BindingPattern::BindingIdentifier(id) = &p.value else {
                        return None;
                    };
                    (id.symbol_id.get() == Some(symbol)).then(|| self.field(key.name.as_str()))
                })
                .unwrap_or_default(),
            _ => Self::Unknown,
        }
    }
    pub(super) fn common(self, other: Self) -> Self {
        if let (Self::Object(a), Self::Object(b)) = (&self, &other) {
            return Self::Object(Rc::new(
                a.iter()
                    .filter(|(k, v)| b.get(*k) == Some(*v))
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect(),
            ));
        }
        if self == other {
            self
        } else {
            Self::Unknown
        }
    }
}

impl Links {
    pub fn scalar_array(&self, e: &Expression<'_>, s: &Scoping) -> bool {
        self.shape(e, s).element().scalar()
    }
    pub fn scalar_read(&self, e: &Expression<'_>, s: &Scoping) -> bool {
        self.shape(e, s).scalar()
    }
    pub fn shape(&self, e: &Expression<'_>, s: &Scoping) -> Shape {
        self.infer(e, s, &mut Vec::new())
    }
    fn infer(&self, e: &Expression<'_>, s: &Scoping, locals: &mut Vec<(SymbolId, Shape)>) -> Shape {
        match unwrap_ts_wrappers(e) {
            Expression::StringLiteral(_)
            | Expression::NumericLiteral(_)
            | Expression::NullLiteral(_)
            | Expression::BooleanLiteral(_) => Shape::Scalar,
            Expression::Identifier(id) => s
                .get_reference(id.reference_id())
                .symbol_id()
                .and_then(|sym| {
                    locals
                        .iter()
                        .rev()
                        .find(|(k, _)| *k == sym)
                        .map(|(_, v)| v)
                        .or_else(|| self.shapes.get(&sym))
                })
                .cloned()
                .unwrap_or_default(),
            Expression::StaticMemberExpression(m) => self
                .infer(&m.object, s, locals)
                .field(m.property.name.as_str()),
            Expression::ComputedMemberExpression(m) => self.infer(&m.object, s, locals).element(),
            Expression::ArrayExpression(a) => Shape::Array(Rc::new(
                a.elements
                    .iter()
                    .map(|item| match item {
                        ArrayExpressionElement::SpreadElement(sp) => {
                            self.infer(&sp.argument, s, locals).element()
                        }
                        _ => item
                            .as_expression()
                            .map(|v| self.infer(v, s, locals))
                            .unwrap_or_default(),
                    })
                    .reduce(Shape::common)
                    .unwrap_or_default(),
            )),
            Expression::ObjectExpression(o) => {
                let mut fields = HashMap::new();
                for prop in &o.properties {
                    let ObjectPropertyKind::ObjectProperty(p) = prop else {
                        return Shape::Unknown;
                    };
                    let PropertyKey::StaticIdentifier(key) = &p.key else {
                        return Shape::Unknown;
                    };
                    fields.insert(key.name.to_string(), self.infer(&p.value, s, locals));
                }
                Shape::Object(Rc::new(fields))
            }
            Expression::CallExpression(c) => {
                let Expression::StaticMemberExpression(m) = unwrap_ts_wrappers(&c.callee) else {
                    return Shape::Unknown;
                };
                let array = self.infer(&m.object, s, locals);
                if !matches!(array, Shape::Array(_)) {
                    return Shape::Unknown;
                }
                match m.property.name.as_str() {
                    "slice" | "filter" | "toSorted" | "toReversed" => array,
                    "includes" | "some" | "every" | "indexOf" | "findIndex" | "join" => {
                        Shape::Scalar
                    }
                    "map" | "flatMap" => {
                        self.project(c, array, s, locals, m.property.name == "flatMap")
                    }
                    _ => Shape::Unknown,
                }
            }
            _ => Shape::Unknown,
        }
    }
    fn project(
        &self,
        c: &oxc_ast::ast::CallExpression<'_>,
        array: Shape,
        s: &Scoping,
        locals: &mut Vec<(SymbolId, Shape)>,
        flatten: bool,
    ) -> Shape {
        let Some(Expression::ArrowFunctionExpression(cb)) =
            c.arguments.first().and_then(|a| a.as_expression())
        else {
            return Shape::Unknown;
        };
        let len = locals.len();
        if let Some(p) = cb.params.items.first() {
            for id in p.pattern.get_binding_identifiers() {
                if let Some(sym) = id.symbol_id.get() {
                    locals.push((sym, array.element().binding(&p.pattern, sym)));
                }
            }
        }
        let result = cb
            .get_expression()
            .map(|v| self.infer(v, s, locals))
            .unwrap_or_default();
        locals.truncate(len);
        if flatten && matches!(result, Shape::Array(_)) {
            result
        } else {
            Shape::Array(Rc::new(result))
        }
    }
}
