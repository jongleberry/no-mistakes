//! Receivers typed by what they are initialised from: `const client = await
//! pool.connect()` takes the declared return type of `connect` on `pool`'s type.
//! A name counts only when the file binds it once, so shadowing cannot alias it.
use super::Type;
use oxc_ast::ast::Expression;
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
enum Raw {
    New(String),
    Var(String),
    Call(Box<Raw>, String, bool),
}

#[derive(Default, Debug)]
pub(crate) struct Derived {
    bound: BTreeMap<String, u32>,
    entries: Vec<(u32, String, Raw)>,
    declared: BTreeMap<String, Type>,
}

impl Derived {
    pub(crate) fn bind(&mut self, name: &str) {
        *self.bound.entry(name.to_string()).or_default() += 1;
    }

    pub(super) fn declare(&mut self, name: &str, ty: Type) {
        self.declared.insert(name.to_string(), ty);
    }

    pub(crate) fn initialiser(&mut self, start: u32, name: &str, init: &Expression<'_>) {
        if let Some(raw) = raw(init, false) {
            self.entries.push((start, name.to_string(), raw));
        }
    }

    /// Types of the initialised bindings that end in a method call.
    pub(super) fn resolve(&self) -> Vec<(u32, Type)> {
        self.entries
            .iter()
            .filter(|(_, _, raw)| matches!(raw, Raw::Call(..)))
            .filter_map(|(start, _, raw)| Some((*start, self.type_of(raw, 0)?)))
            .collect()
    }

    fn type_of(&self, raw: &Raw, depth: u8) -> Option<Type> {
        if depth > 8 {
            return None;
        }
        match raw {
            Raw::New(name) => (self.bound.get(name) == Some(&1)).then(|| Type::Name(name.clone())),
            Raw::Var(name) => {
                if self.bound.get(name) != Some(&1) {
                    return None;
                }
                if let Some(ty) = self.declared.get(name) {
                    return Some(ty.clone());
                }
                let (_, _, raw) = self.entries.iter().find(|(_, key, _)| key == name)?;
                self.type_of(raw, depth + 1)
            }
            Raw::Call(base, method, awaited) => Some(Type::Call(
                Box::new(self.type_of(base, depth + 1)?),
                method.clone(),
                *awaited,
            )),
        }
    }
}

fn raw(expr: &Expression<'_>, awaited: bool) -> Option<Raw> {
    match expr.get_inner_expression() {
        Expression::AwaitExpression(inner) if !awaited => raw(&inner.argument, true),
        Expression::NewExpression(new) if !awaited => match new.callee.get_inner_expression() {
            Expression::Identifier(id) => Some(Raw::New(id.name.to_string())),
            _ => None,
        },
        Expression::Identifier(id) if !awaited => Some(Raw::Var(id.name.to_string())),
        Expression::CallExpression(call) if !call.optional => {
            let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression()
            else {
                return None;
            };
            if member.optional {
                return None;
            }
            let base = raw(&member.object, false)?;
            matches!(base, Raw::New(_) | Raw::Var(_))
                .then(|| Raw::Call(Box::new(base), member.property.name.to_string(), awaited))
        }
        _ => None,
    }
}
