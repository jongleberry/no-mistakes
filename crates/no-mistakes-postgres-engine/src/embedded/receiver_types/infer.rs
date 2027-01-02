//! Receivers typed by what they are initialised from: `const client = await
//! pool.connect()` takes the declared return type of `connect` on `pool`'s type.
//! A name counts only when the file binds it once, so shadowing cannot alias it.
use super::{MethodCall, Type};
use oxc_ast::ast::Expression;
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
enum Raw {
    Invoke(String, bool),
    Context(String, usize, usize),
    New(String),
    Var(String),
    Call(Box<Raw>, MethodCall, bool),
}

#[derive(Default, Debug)]
pub(crate) struct Derived {
    pub(super) constructed: std::collections::BTreeSet<u32>,
    bound: BTreeMap<String, u32>,
    entries: Vec<(u32, String, Raw)>,
    factories: BTreeMap<String, usize>,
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
            if matches!(raw, Raw::New(_)) {
                self.constructed.insert(start);
            }
            if matches!(raw, Raw::Invoke(..)) {
                self.factories.insert(name.to_owned(), self.entries.len());
            }
            self.entries.push((start, name.to_string(), raw));
        }
    }

    /// Direct factory results already have a separate ownership proof.
    /// Follow a free call only for a factory result or a configured module import.
    pub(super) fn resolve(&self, configured: impl Fn(&str) -> bool) -> Vec<(u32, Type)> {
        self.entries
            .iter()
            .filter(|(_, _, raw)| match raw {
                Raw::Invoke(name, _) => self.factories.contains_key(name) || configured(name),
                Raw::Call(..) | Raw::Context(..) => true,
                _ => false,
            })
            .filter_map(|(start, _, raw)| Some((*start, self.type_of(raw, 0)?)))
            .collect()
    }

    fn type_of(&self, raw: &Raw, depth: u8) -> Option<Type> {
        if depth > 8 {
            return None;
        }
        match raw {
            Raw::Context(name, arg, param) if self.bound.get(name) == Some(&1) => Some(project(
                project(Type::Name(name.clone()), super::Step::Parameter(*arg)),
                super::Step::Parameter(*param),
            )),
            Raw::Context(..) => None,
            Raw::Invoke(name, awaited) => {
                if self.bound.get(name) != Some(&1) {
                    return None;
                }
                let base = if let Some(index) = self.factories.get(name) {
                    self.type_of(&self.entries[*index].2, depth + 1)?
                } else {
                    Type::Name(name.clone())
                };
                Some(project(base, super::Step::Invoke(*awaited)))
            }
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
            if let Expression::Identifier(id) = call.callee.get_inner_expression() {
                return Some(Raw::Invoke(id.name.to_string(), awaited));
            }
            let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression()
            else {
                return None;
            };
            if member.optional {
                return None;
            }
            let base = raw(&member.object, false)?;
            matches!(base, Raw::New(_) | Raw::Var(_)).then(|| {
                Raw::Call(
                    Box::new(base),
                    MethodCall::new(member.property.name.as_str(), call),
                    awaited,
                )
            })
        }
        _ => None,
    }
}

fn project(base: Type, step: super::Step) -> Type {
    Type::Project(Box::new(base), step)
}

impl Derived {
    pub(crate) fn context(&mut self, call: &oxc_ast::ast::CallExpression<'_>) {
        let Expression::Identifier(helper) = call.callee.get_inner_expression() else {
            return;
        };
        for (arg, item) in call.arguments.iter().enumerate() {
            if matches!(item, oxc_ast::ast::Argument::SpreadElement(_)) {
                break;
            }
            let Some(Expression::ArrowFunctionExpression(callback)) = item.as_expression() else {
                continue;
            };
            for (index, param) in callback.params.items.iter().enumerate() {
                if param.type_annotation.is_some() {
                    continue;
                }
                if let oxc_ast::ast::BindingPattern::BindingIdentifier(id) = &param.pattern {
                    self.entries.push((
                        id.span.start,
                        id.name.to_string(),
                        Raw::Context(helper.name.to_string(), arg, index),
                    ));
                }
            }
        }
    }
}

impl super::Parameters {
    pub(crate) fn direct(
        &self,
        receiver: &Expression<'_>,
        live: impl Fn(&str) -> bool,
    ) -> Option<(u32, Vec<String>, super::Request)> {
        use oxc_span::GetSpan;
        let raw = raw(receiver, false)?;
        let Raw::Call(base, ..) = &raw else {
            return None;
        };
        if matches!(base.as_ref(),Raw::Var(name) if !live(name)) {
            return None;
        }
        let mut ty = self.derived.type_of(&raw, 0)?;
        super::syntax::shadow(&mut ty, receiver.span().start, &self.shadows);
        Some((
            receiver.span().start,
            Vec::new(),
            super::Request(vec![super::Requirement {
                ty,
                path: Vec::new(),
                reason: None,
                absent_ok: false,
                configured_executor_key: false,
            }]),
        ))
    }
}
