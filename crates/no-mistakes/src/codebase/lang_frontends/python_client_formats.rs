// Keep imported values symbolic until the ordinary Python resolver selects a file.
use super::{template, Reads};
use regex::Regex;
use ruff_python_ast::{Expr, Operator};
use std::sync::LazyLock;

pub(super) const TEXT: &str = "<url text>";

pub(super) enum Value {
    Text(String),
    Imported(String),
    Join(Box<Self>, Box<Self>),
    Format(Box<Self>, bool),
}

impl Value {
    pub(super) fn render(&self, lookup: &impl Fn(&str) -> Option<String>) -> String {
        match self {
            Self::Text(text) => text.clone(),
            Self::Imported(name) => lookup(name).unwrap_or_else(|| "\0".into()),
            Self::Join(left, right) => left.render(lookup) + &right.render(lookup),
            Self::Format(value, percent) => fields(&value.render(lookup), *percent),
        }
    }
}

// Match replacement fields on decoded Ruff literals. Escaped delimiters are
// literal text. An unsupported format must never become a literal route.
fn fields(text: &str, percent: bool) -> String {
    static BRACES: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\{\{|\}\}|\{(?:[^{}]|\{[^{}]*\})*\}|[{}]").unwrap());
    static PERCENT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"%%|%(?:\([^)]+\))?[#0 +\-]*[0-9*]*(?:\.[0-9*]+)?[hlL]?[diouxXeEfFgGcrsa]|%")
            .unwrap()
    });
    let pattern = if percent { &PERCENT } else { &BRACES };
    pattern
        .replace_all(text, |captures: &regex::Captures<'_>| match &captures[0] {
            "%%" => "%",
            "{{" => "{",
            "}}" => "}",
            _ => "\0",
        })
        .into_owned()
}

impl Reads<'_, '_> {
    fn reference(&self, expr: &Expr) -> Option<String> {
        match expr {
            Expr::Name(name) => self.imports.get(name.id.as_str()).cloned(),
            Expr::Attribute(attr) => {
                if let Some(value) = super::binding(expr).and_then(|key| self.imports.get(&key)) {
                    return Some(value.clone());
                }
                let mut base = self.reference(&attr.value)?;
                if let Expr::Name(receiver) = attr.value.as_ref() {
                    if matches!(base.as_str(), "<parameter>" | "<django test>") {
                        base = self
                            .imports
                            .get(&format!("<owner>{}", receiver.id))?
                            .clone();
                    }
                }
                if base.starts_with(TEXT) {
                    return None;
                }
                let name = format!("{base}.{}", attr.attr);
                Some(self.imports.get(&name).cloned().unwrap_or(name))
            }
            _ => None,
        }
    }

    fn operand(&self, expr: &Expr) -> Value {
        self.computed(expr).unwrap_or_else(|| match expr {
            Expr::StringLiteral(s) => Value::Text(s.value.to_str().into()),
            Expr::FString(f) => Value::Text(template(&f.value)),
            _ => match self.reference(expr) {
                Some(name) => match name.strip_prefix(TEXT) {
                    Some(text) => Value::Text(text.into()),
                    None => Value::Imported(name),
                },
                None => Value::Text("\0".into()),
            },
        })
    }

    pub(super) fn computed(&self, expr: &Expr) -> Option<Value> {
        match expr {
            Expr::BinOp(b) if b.op == Operator::Add => Some(Value::Join(
                Box::new(self.operand(&b.left)),
                Box::new(self.operand(&b.right)),
            )),
            Expr::BinOp(b) if b.op == Operator::Mod => {
                Some(Value::Format(Box::new(self.operand(&b.left)), true))
            }
            Expr::Call(call) => {
                let Expr::Attribute(attr) = call.func.as_ref() else {
                    return None;
                };
                (attr.attr.as_str() == "format")
                    .then(|| Value::Format(Box::new(self.operand(&attr.value)), false))
            }
            _ => None,
        }
    }
}
