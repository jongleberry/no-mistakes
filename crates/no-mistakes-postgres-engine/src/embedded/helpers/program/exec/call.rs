//! Calls from one helper into another.

use super::super::{CallArg, Expr};
use super::alias::{may_hold_sql, repeats_builder};
use super::applied::{apply, noted};
use super::bind::primitive;
use super::val::{Obj, Path, Val};
use super::{Callee, Machine};
use crate::embedded::helpers::{FragmentArg, LiteralArg, SiteArg};

/// What a callee is told about an argument (`None` for a [`Val::Free`]).
fn site_arg(value: &Val, path: &Path, strict: bool) -> Option<SiteArg> {
    Some(match value {
        Val::Str(text) => SiteArg::Literal(LiteralArg::bare(text.value.clone())),
        Val::Bool(value) => SiteArg::Bool(*value),
        Val::Null => SiteArg::Null,
        Val::Undef => SiteArg::Undefined,
        Val::Unknown | Val::Num(_) => SiteArg::Scalar,
        Val::Hidden(_) => SiteArg::Hidden,
        Val::Free => return None,
        Val::Sql(id) if path.heap[*id].lent => fragment(*id, path)?,
        Val::Sql(_) => SiteArg::Builder,
        Val::Arr(items) => SiteArg::Array(
            items
                .iter()
                .map(|item| nested_arg(item, path, strict))
                .collect::<Option<_>>()?,
        ),
        Val::Obj(Obj { props, open: true }) => open_object(props, path, strict),
        Val::Obj(Obj { props, .. }) => SiteArg::Object(
            props
                .iter()
                .map(|(key, value)| Some((key.clone(), nested_arg(value, path, strict)?)))
                .collect::<Option<_>>()?,
        ),
    })
}

/// An object with unknown properties; keeps known ones only when one is a
/// fragment or, in a non-strict run, may be SQL.
fn open_object(props: &[(String, Val)], path: &Path, strict: bool) -> SiteArg {
    let unread = if strict {
        SiteArg::Scalar
    } else {
        SiteArg::Hidden
    };
    let known = props
        .iter()
        .map(|(key, value)| {
            let arg = nested_arg(value, path, strict).unwrap_or(unread.clone());
            (key.clone(), arg)
        })
        .collect();
    let object = SiteArg::OpenObject(known);
    if object.holds_fragment() || !strict && props.iter().any(|(_, value)| may_hold_sql(value)) {
        object
    } else {
        SiteArg::Scalar
    }
}

/// A value inside an object or array. The callee may only read a builder in
/// there: the caller would not see what it appends.
fn nested_arg(value: &Val, path: &Path, strict: bool) -> Option<SiteArg> {
    match value {
        Val::Sql(id) => fragment(*id, path),
        other => site_arg(other, path, strict),
    }
}

/// A builder's text, lent to be read. `None` when a caller owns it, because
/// what it held before this helper ran is not visible, or when its text is lost.
fn fragment(id: usize, path: &Path) -> Option<SiteArg> {
    let heap = &path.heap[id];
    (heap.param.is_none() && !heap.lost)
        .then(|| SiteArg::Fragment(FragmentArg(Box::new(heap.text.clone()))))
}

/// The same arguments with every builder lent instead of handed over.
fn lent(values: &[Val], path: &Path, strict: bool) -> Option<Vec<SiteArg>> {
    values
        .iter()
        .map(|value| nested_arg(value, path, strict))
        .collect()
}

impl Machine<'_> {
    /// Calls helper `name`. As a statement, skips a callee that is
    /// [`Callee::Silent`] with no builder, or satisfies [`Callees::keeps_builders`].
    /// Non-strict runs also skip [`Callee::Unresolved`] and lose touched builders.
    pub(super) fn call(
        &mut self,
        name: &str,
        args: &[Expr],
        path: Path,
        statement: bool,
        mark: u32,
    ) -> Option<Vec<(Path, Val)>> {
        // A parameter or local of that name is a value, not the module's helper.
        if path.lookup(name).is_some() {
            return None;
        }
        let exprs: Vec<&Expr> = args.iter().collect();
        let mut out = Vec::new();
        for (path, mut values) in self.eval_all(&exprs, path)? {
            for (value, expr) in values.iter_mut().zip(args) {
                self.name_list(expr, value, &path);
            }
            match self.call_with(name, &values, &path, statement, mark) {
                Some(done) => out.extend(done),
                None if statement
                    && self
                        .callees
                        .keeps_builders(name, &call_args(&values, self.strict)) =>
                {
                    out.push((path, Val::Unknown));
                }
                None => return None,
            }
        }
        Some(out)
    }

    fn call_with(
        &mut self,
        name: &str,
        values: &[Val],
        path: &Path,
        statement: bool,
        mark: u32,
    ) -> Option<Vec<(Path, Val)>> {
        if repeats_builder(values, path) {
            return None;
        }
        let site = values
            .iter()
            .map(|value| site_arg(value, path, self.strict))
            .collect::<Option<Vec<_>>>()?;
        let mut callee = self.callees.call(name, &site, self.strict);
        // A helper that reads a builder's text cannot run on one it was
        // handed to append to.
        if !matches!(callee, Callee::Done(_)) && site.contains(&SiteArg::Builder) {
            if let Some(site) = lent(values, path, self.strict) {
                if let Callee::Done(outcomes) = self.callees.call(name, &site, self.strict) {
                    callee = Callee::Done(outcomes);
                }
            }
        }
        match callee {
            Callee::Failed => None,
            Callee::Unresolved if self.strict => None,
            Callee::Unresolved | Callee::Silent => {
                if !statement || !site.iter().all(primitive) {
                    return None;
                }
                let mut path = path.clone();
                if matches!(callee, Callee::Unresolved) {
                    values.iter().for_each(|value| path.lose(value));
                }
                Some(vec![(path, Val::Unknown)])
            }
            Callee::Done(outcomes) => outcomes
                .into_iter()
                .map(|outcome| apply(path.clone(), values, noted(outcome, mark)))
                .collect(),
        }
    }
}

fn call_args(values: &[Val], strict: bool) -> Vec<CallArg> {
    values.iter().map(|v| call_arg(v, strict)).collect()
}

fn call_arg(value: &Val, strict: bool) -> CallArg {
    match value {
        Val::Sql(_) => CallArg::Builder,
        Val::Obj(o) => {
            let props: Vec<_> = o
                .props
                .iter()
                .map(|(k, v)| (k.clone(), call_arg(v, strict)))
                .collect();
            if !o.open && props.iter().all(|(_, v)| *v == CallArg::NoBuilder) {
                CallArg::NoBuilder
            } else {
                CallArg::Object(props, o.open)
            }
        }
        Val::Arr(xs) if xs.iter().all(|v| call_arg(v, strict) == CallArg::NoBuilder) => {
            CallArg::NoBuilder
        }
        Val::Unknown if strict => CallArg::MayHoldBuilder,
        other if !may_hold_sql(other) => CallArg::NoBuilder,
        _ => CallArg::MayHoldBuilder,
    }
}
