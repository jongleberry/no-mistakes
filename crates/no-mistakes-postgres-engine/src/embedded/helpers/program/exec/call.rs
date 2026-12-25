//! Calls from one helper into another.

use super::super::Expr;
use super::alias::{may_hold_sql, repeats_builder};
use super::bind::primitive;
use super::ops::SPREAD;
use super::val::{Obj, Path, Text, Val};
use super::{Callee, Machine, Outcome, Ret};
use crate::embedded::helpers::{FragmentArg, LiteralArg, SiteArg};

/// What a callee is told about an argument value. `None` for a [`Val::Free`]:
/// a name the helper does not bind, or a destructured builder field whose value
/// is not known.
fn site_arg(value: &Val, path: &Path, strict: bool) -> Option<SiteArg> {
    Some(match value {
        Val::Str(text) => SiteArg::Literal(LiteralArg::bare(text.value.clone())),
        Val::Bool(value) => SiteArg::Bool(*value),
        Val::Null => SiteArg::Null,
        Val::Undef => SiteArg::Undefined,
        Val::Unknown | Val::Scalar | Val::Num(_) => SiteArg::Scalar,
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

/// An object with properties that are not known. The callee is told the others
/// only when one is a fragment it may read, or, in a run that is not strict, may
/// be SQL: the callee must not bind that, and a call which is not run could
/// change it.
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
    /// Calls helper `name`. As a statement, a callee that is handed no builder
    /// and could not be run is ignored when it is [`Callee::Silent`]. A run that
    /// is not strict also skips one that is [`Callee::Unresolved`], and loses the
    /// text of every builder that call could append to.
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
        for (mut path, mut values) in self.eval_all(&exprs, path)? {
            for (value, expr) in values.iter_mut().zip(args) {
                self.name_list(expr, value, &path);
            }
            if repeats_builder(&values, &path) {
                return None;
            }
            let site = values
                .iter()
                .map(|value| site_arg(value, &path, self.strict))
                .collect::<Option<Vec<_>>>()?;
            let mut callee = self.callees.call(name, &site, self.strict);
            // A helper that reads a builder's text cannot run on one it was
            // handed to append to.
            if !matches!(callee, Callee::Done(_)) && site.contains(&SiteArg::Builder) {
                if let Some(site) = lent(&values, &path, self.strict) {
                    if let Callee::Done(outcomes) = self.callees.call(name, &site, self.strict) {
                        callee = Callee::Done(outcomes);
                    }
                }
            }
            match callee {
                Callee::Failed => return None,
                Callee::Unresolved if self.strict => return None,
                Callee::Unresolved | Callee::Silent => {
                    if !statement || !site.iter().all(primitive) {
                        return None;
                    }
                    if matches!(callee, Callee::Unresolved) {
                        values.iter().for_each(|value| path.lose(value));
                    }
                    out.push((path, Val::Unknown));
                }
                Callee::Done(outcomes) => {
                    for mut outcome in outcomes {
                        let suffixes = outcome.suffixes.iter_mut();
                        for suffix in suffixes.filter_map(|(_, suffix)| suffix.as_mut()) {
                            suffix.invocations.record(suffix.sql.len(), mark);
                        }
                        match &mut outcome.ret {
                            Ret::Sql(text) | Ret::Str(_, Some(text)) => {
                                text.invocations.record(text.sql.len(), mark);
                            }
                            _ => {}
                        }
                        out.push(apply(path.clone(), &values, outcome)?);
                    }
                }
            }
        }
        Some(out)
    }
}

fn apply(mut path: Path, values: &[Val], outcome: Outcome) -> Option<(Path, Val)> {
    path.append_suffixes(values, outcome.suffixes);
    let value = match outcome.ret {
        Ret::Void => Val::Undef,
        Ret::Str(value, prov) => Val::Str(Text { value, prov }),
        Ret::Sql(text) => path.new_builder(text, None),
        Ret::Held(params) => path.returned_holder(values, &params),
        Ret::TextObj(text, held) => {
            let holder = held.map(|params| path.returned_holder(values, &params));
            let mut props: Vec<_> = holder
                .map(|value| (SPREAD.into(), value))
                .into_iter()
                .collect();
            let value = text.sql.clone();
            let prov = Some(text);
            props.push(("text".into(), Val::Str(Text { value, prov })));
            Val::Obj(Obj { props, open: true })
        }
        Ret::Param(index) => values.get(index)?.clone(),
    };
    Some((path, value))
}
