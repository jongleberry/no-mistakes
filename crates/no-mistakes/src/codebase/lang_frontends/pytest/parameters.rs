use super::names::Names;
use ruff_python_ast::{Expr, Stmt, StmtFunctionDef};
use std::collections::BTreeSet;

pub(in crate::codebase::lang_frontends) fn patch_fixture(name: &str) -> bool {
    matches!(
        name,
        "monkeypatch"
            | "mocker"
            | "class_mocker"
            | "module_mocker"
            | "package_mocker"
            | "session_mocker"
    )
}

impl Names {
    pub(super) fn direct_params(&self, expr: &Expr) -> BTreeSet<String> {
        let mut direct = BTreeSet::new();
        for mark in elements(expr) {
            let Some(call) = self.mark(".parametrize", mark) else {
                continue;
            };
            let args = &call.arguments;
            let Some(names) = args.find_argument_value("argnames", 0) else {
                continue;
            };
            for name in strings(names) {
                if !args
                    .find_argument_value("indirect", 2)
                    .is_some_and(|arg| match arg {
                        Expr::BooleanLiteral(flag) => flag.value,
                        other => strings(other).any(|item| item == name),
                    })
                {
                    direct.insert(name.to_owned());
                }
            }
        }
        direct
    }
}

fn strings(expr: &Expr) -> impl Iterator<Item = &str> {
    elements(expr)
        .iter()
        .filter_map(|item| match item {
            Expr::StringLiteral(s) => Some(s.value.to_str()),
            _ => None,
        })
        .flat_map(|s| s.split(',').map(str::trim))
}

fn elements(expr: &Expr) -> &[Expr] {
    match expr {
        Expr::List(list) => &list.elts,
        Expr::Tuple(tuple) => &tuple.elts,
        _ => std::slice::from_ref(expr),
    }
}

/// Keep the ordinary loose-name fallback for each possible fixture, including
/// project overrides of built-ins. Only unrelated providers can be narrowed.
pub(super) fn lookups(
    body: &[Stmt],
    names: &Names,
    known: &mut BTreeSet<u32>,
    loose: &mut BTreeSet<String>,
) {
    let mut single = None;
    let mut skips = BTreeSet::new();
    for statement in body {
        match statement {
            Stmt::Assign(assign) => {
                if let [Expr::Name(name)] = assign.targets.as_slice() {
                    if names.mark(".skipif", &assign.value).is_some()
                        && !names.star
                        && single
                            .get_or_insert_with(|| super::super::python::single_assignments(body))
                            .contains(name.id.as_str())
                    {
                        skips.insert(name.id.as_str());
                    }
                }
            }
            Stmt::FunctionDef(function) if function.name.starts_with("test") => {
                if let Some((offset, choices)) = literal_lookup(names, function, &skips) {
                    known.insert(offset);
                    loose.extend(choices);
                }
            }
            _ => {}
        }
    }
}

/// Only the first executable statement sees an unmodified argument. Restrict
/// this to direct parameters, since an indirect fixture can return any name.
fn literal_lookup(
    names: &Names,
    function: &StmtFunctionDef,
    skips: &BTreeSet<&str>,
) -> Option<(u32, Vec<String>)> {
    let mut body = function.body.iter();
    let first = body.next()?;
    let statement = match first {
        Stmt::Expr(doc) if matches!(doc.value.as_ref(), Expr::StringLiteral(_)) => body.next()?,
        _ => first,
    };
    let Stmt::Assign(assign) = statement else {
        return None;
    };
    let Expr::Call(call) = assign.value.as_ref() else {
        return None;
    };
    let Expr::Attribute(method) = call.func.as_ref() else {
        return None;
    };
    if method.attr.as_str() != "getfixturevalue"
        || !call.arguments.keywords.is_empty()
        || !matches!(method.value.as_ref(), Expr::Name(receiver) if receiver.id == "request")
    {
        return None;
    }
    let [Expr::Name(argument)] = call.arguments.args.as_ref() else {
        return None;
    };
    let key = argument.id.as_str();
    if !function
        .parameters
        .args
        .iter()
        .any(|arg| arg.parameter.name.as_str() == key && arg.default.is_none())
    {
        return None;
    }
    let choices = direct_choices(names, function, skips, key)?;
    Some((call.arguments.range.end().to_u32(), choices))
}

fn direct_choices(
    names: &Names,
    function: &StmtFunctionDef,
    skips: &BTreeSet<&str>,
    key: &str,
) -> Option<Vec<String>> {
    let mut choices = None;
    for decorator in &function.decorator_list {
        let expr = &decorator.expression;
        if matches!(expr, Expr::Name(name) if skips.contains(name.id.as_str()))
            || names.mark(".skipif", expr).is_some()
        {
            continue;
        }
        let mark = names.mark(".parametrize", expr)?;
        let [Expr::StringLiteral(param), values] = mark.arguments.args.as_ref() else {
            return None;
        };
        if !mark.arguments.keywords.is_empty() {
            return None;
        }
        if param.value.to_str() != key {
            continue;
        }
        if choices.is_some() || !matches!(values, Expr::List(_) | Expr::Tuple(_)) {
            return None;
        }
        choices = Some(
            elements(values)
                .iter()
                .map(|value| match value {
                    Expr::StringLiteral(s) => Some(s.value.to_str().to_owned()),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()?,
        );
    }
    choices
}
