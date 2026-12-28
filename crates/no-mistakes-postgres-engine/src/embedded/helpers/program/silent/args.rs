//! Call-site builder shapes for [`super::Reader`].

use crate::embedded::helpers::program::{Expr, Program, Stmt};

/// Call-site builder status of one argument passed to a helper.
#[derive(Clone, PartialEq, Eq)]
pub enum CallArg {
    /// Holds no `SQLStatement` builder (plain data, NOT a callable receiver).
    NoBuilder,
    /// Directly a `SQLStatement` builder (`Val::Sql(_)`).
    Builder,
    /// Closed (`open == false`) or open (`open == true`) object literal.
    Object(std::sync::Arc<[(String, CallArg)]>, bool),
    /// May hold a builder at unknown depth.
    MayHoldBuilder,
}

#[derive(Clone, Copy)]
pub(super) enum ArgMode<'a> {
    Strict,
    CallSite(&'a [CallArg]),
    Potential,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ArgRole {
    NoBuilder,
    Builder,
    MayHoldBuilder,
}

static NO_BUILDER: CallArg = CallArg::NoBuilder;
static MAY_HOLD: CallArg = CallArg::MayHoldBuilder;

impl<'a> super::Reader<'a> {
    /// Whether `name` comes from the module of a helper, like a constant or an import. A call that
    /// gets it could read it without the argument too.
    pub(super) fn module_name(&self, name: &str) -> bool {
        self.helper.is_some_and(|helper| {
            helper.top_level && name != "arguments" && !self.is_bound(helper, name)
        })
    }

    pub(super) fn external_value(&mut self, value: &'a Expr) -> bool {
        let Some(helper) = self.helper else {
            return false;
        };
        if self.callable_plain(value) {
            return true;
        }
        match value {
            Expr::Ident(name) => !self.is_bound(helper, name),
            Expr::Member(object, _) | Expr::Await(object) => self.external_value(object),
            Expr::ComputedMember(object, key) => self.external_value(object) && self.harmless(key),
            Expr::And(l, r) | Expr::Or(l, r) | Expr::Nullish(l, r) | Expr::Cond(_, l, r) => {
                self.external_value(l) && self.external_value(r)
            }
            Expr::Array(items) => items.iter().all(|item| self.external_value(item)),
            _ => false,
        }
    }
}

pub(super) fn has_bound(bound: &[(&str, bool)], name: &str) -> bool {
    bound.iter().any(|(known, _)| *known == name)
}

pub(super) fn is_safe_callback(bound: &[(&str, bool)], name: &str) -> bool {
    bound
        .iter()
        .rev()
        .find(|(known, _)| *known == name)
        .is_some_and(|(_, safe)| *safe)
}

pub(super) fn binds_param(helper: &Program, name: &str) -> bool {
    helper.params.iter().any(|param| match &param.fields {
        Some(fields) => fields.iter().any(|field| field.name == name),
        None => param.name == name,
    })
}

/// Returns the root identifier of a static member chain (`a.b.c` -> `"a"`).
pub(super) fn member_root(mut expr: &Expr) -> Option<&str> {
    while let Expr::Member(object, _) = expr {
        expr = object;
    }
    match expr {
        Expr::Ident(name) => Some(name.as_str()),
        _ => None,
    }
}

/// Resolves the call-site [`ArgRole`] of an identifier or static member chain.
pub(super) fn expr_arg_role(
    helper: &Program,
    args: &[CallArg],
    mut expr: &Expr,
    blocked: &dyn Fn(&str) -> bool,
) -> Option<ArgRole> {
    let mut keys = Vec::new();
    while let Expr::Member(object, key) = expr {
        keys.push(key.as_str());
        expr = object;
    }
    let Expr::Ident(root) = expr else {
        return None;
    };
    if blocked(root.as_str()) {
        return None;
    }
    keys.reverse();
    let mut current = find_param_arg(helper, args, root.as_str())?;
    for key in keys {
        current = step_prop(current, key);
    }
    Some(direct_role(current))
}

fn find_param_arg<'a>(helper: &Program, args: &'a [CallArg], name: &str) -> Option<&'a CallArg> {
    for (index, param) in helper.params.iter().enumerate() {
        let arg = args.get(index).unwrap_or(&NO_BUILDER);
        match &param.fields {
            None if param.name == name => return Some(arg),
            Some(fields) => {
                if let Some(field) = fields.iter().find(|field| field.name == name) {
                    return Some(step_prop(arg, &field.key));
                }
            }
            None => {}
        }
    }
    None
}

fn step_prop<'a>(arg: &'a CallArg, key: &str) -> &'a CallArg {
    match arg {
        CallArg::NoBuilder => &NO_BUILDER,
        CallArg::Object(props, open) => match props.iter().find(|(k, _)| k == key) {
            Some((_, value)) => value,
            None if !*open => &NO_BUILDER,
            None => &MAY_HOLD,
        },
        CallArg::Builder | CallArg::MayHoldBuilder => &MAY_HOLD,
    }
}

fn direct_role(arg: &CallArg) -> ArgRole {
    match arg {
        CallArg::NoBuilder => ArgRole::NoBuilder,
        CallArg::Builder => ArgRole::Builder,
        CallArg::Object(..) | CallArg::MayHoldBuilder => ArgRole::MayHoldBuilder,
    }
}

pub(super) fn lets(body: &[Stmt], name: &str) -> bool {
    body.iter().any(|statement| match statement {
        Stmt::Let(known, _) => known == name,
        Stmt::Destructure(bindings) => bindings.iter().any(|(known, _)| known == name),
        Stmt::ForOf(known, _, body) => known == name || lets(body, name),
        Stmt::If(_, then, otherwise) => lets(then, name) || lets(otherwise, name),
        Stmt::Try(try_body, catch_param, catch_body, finally_body) => {
            catch_param.as_deref() == Some(name)
                || lets(try_body, name)
                || lets(catch_body, name)
                || lets(finally_body, name)
        }
        _ => false,
    })
}

pub(super) fn has_throw(body: &[Stmt]) -> bool {
    body.iter().any(|statement| match statement {
        Stmt::LengthGuard(..) | Stmt::Throw => true,
        Stmt::If(_, then, otherwise) => has_throw(then) || has_throw(otherwise),
        Stmt::ForOf(_, _, inner) => has_throw(inner),
        Stmt::Try(try_body, _, catch_body, finally_body) => {
            has_throw(try_body) || has_throw(catch_body) || has_throw(finally_body)
        }
        _ => false,
    })
}
