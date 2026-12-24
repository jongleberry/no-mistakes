//! Calls from one helper into another.

use super::super::Expr;
use super::val::{empty_sql, Obj, Path, Text, Val};
use super::{Callee, Machine, Outcome, Ret};
use crate::embedded::helpers::split::compose;
use crate::embedded::helpers::{FragmentArg, LiteralArg, SiteArg};

/// What a callee is told about an argument value. `None` for a [`Val::Free`]:
/// a name the helper does not bind, or a destructured builder field whose value
/// is not known.
fn site_arg(value: &Val, path: &Path) -> Option<SiteArg> {
    Some(match value {
        Val::Str(text) => SiteArg::Literal(LiteralArg::bare(text.value.clone())),
        Val::Bool(value) => SiteArg::Bool(*value),
        Val::Null => SiteArg::Null,
        Val::Undef => SiteArg::Undefined,
        Val::Unknown | Val::Num(_) => SiteArg::Scalar,
        Val::Free => return None,
        Val::Sql(id) if path.heap[*id].lent => fragment(*id, path)?,
        Val::Sql(_) => SiteArg::Builder,
        Val::Arr(items) => SiteArg::Array(
            items
                .iter()
                .map(|item| nested_arg(item, path))
                .collect::<Option<_>>()?,
        ),
        Val::Obj(Obj { props, open: true }) => open_object(props, path),
        Val::Obj(Obj { props, .. }) => SiteArg::Object(
            props
                .iter()
                .map(|(key, value)| Some((key.clone(), nested_arg(value, path)?)))
                .collect::<Option<_>>()?,
        ),
    })
}

/// An object with properties that are not known. The callee is told the others
/// only when one is a fragment it may read.
fn open_object(props: &[(String, Val)], path: &Path) -> SiteArg {
    let known = props
        .iter()
        .map(|(key, value)| {
            let value = nested_arg(value, path).unwrap_or(SiteArg::Scalar);
            (key.clone(), value)
        })
        .collect();
    let object = SiteArg::OpenObject(known);
    if object.holds_fragment() {
        object
    } else {
        SiteArg::Scalar
    }
}

/// A value inside an object or array. The callee may only read a builder in
/// there: the caller would not see what it appends.
fn nested_arg(value: &Val, path: &Path) -> Option<SiteArg> {
    match value {
        Val::Sql(id) => fragment(*id, path),
        other => site_arg(other, path),
    }
}

/// A builder's text, lent to be read. `None` when a caller owns it, because
/// what it held before this helper ran is not visible.
fn fragment(id: usize, path: &Path) -> Option<SiteArg> {
    let heap = &path.heap[id];
    heap.param
        .is_none()
        .then(|| SiteArg::Fragment(FragmentArg(Box::new(heap.text.clone()))))
}

/// The same arguments with every builder lent instead of handed over.
fn lent(values: &[Val], path: &Path) -> Option<Vec<SiteArg>> {
    values.iter().map(|value| nested_arg(value, path)).collect()
}

impl Machine<'_> {
    /// Calls helper `name`. As a statement, a callee that is handed no builder
    /// and could not be run is ignored when it is [`Callee::Silent`]. A run that
    /// is not strict also ignores one that is [`Callee::Unresolved`].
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
        for (path, values) in self.eval_all(&exprs, path)? {
            if repeats_builder(&values) {
                return None;
            }
            let site = values
                .iter()
                .map(|value| site_arg(value, &path))
                .collect::<Option<Vec<_>>>()?;
            let mut callee = self.callees.call(name, &site, self.strict);
            // A helper that reads a builder's text cannot run on one it was
            // handed to append to.
            if !matches!(callee, Callee::Done(_)) && site.contains(&SiteArg::Builder) {
                if let Some(site) = lent(&values, &path) {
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
                    out.push((path, Val::Unknown));
                }
                Callee::Done(outcomes) => {
                    for mut outcome in outcomes {
                        for (_, suffix) in &mut outcome.suffixes {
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

/// The same builder at two parameters: the callee's appends would alias.
fn repeats_builder(values: &[Val]) -> bool {
    let ids: Vec<usize> = values
        .iter()
        .filter_map(|value| match value {
            Val::Sql(id) => Some(*id),
            _ => None,
        })
        .collect();
    ids.iter().enumerate().any(|(i, id)| ids[..i].contains(id))
}

/// A value a callee is not taken to use to change the caller's SQL. An object
/// with unknown properties counts whatever else it holds.
fn primitive(arg: &SiteArg) -> bool {
    matches!(
        arg,
        SiteArg::Literal(_)
            | SiteArg::Bool(_)
            | SiteArg::Null
            | SiteArg::Undefined
            | SiteArg::Scalar
            | SiteArg::OpenObject(_)
    )
}

fn apply(mut path: Path, values: &[Val], outcome: Outcome) -> Option<(Path, Val)> {
    for (index, suffix) in outcome.suffixes {
        let Some(Val::Sql(id)) = values.get(index) else {
            continue;
        };
        let base = std::mem::replace(&mut path.heap[*id].text, empty_sql());
        path.heap[*id].text = compose([base, suffix]).unwrap_or_else(empty_sql);
    }
    let value = match outcome.ret {
        Ret::Void => Val::Undef,
        Ret::Str(value, prov) => Val::Str(Text { value, prov }),
        Ret::Sql(text) => path.new_builder(text, None),
        Ret::TextObj(text) => Val::Obj(super::val::Obj {
            props: vec![(
                "text".to_string(),
                Val::Str(Text {
                    value: text.sql.clone(),
                    prov: Some(text),
                }),
            )],
            open: true,
        }),
        Ret::Param(index) => values.get(index)?.clone(),
    };
    Some((path, value))
}
