//! Calls from one helper into another.

use super::super::Expr;
use super::alias::{builders_in, repeats_builder};
use super::applied::{apply, noted};
use super::bind::primitive;
use super::val::{empty_sql, Obj, Path, Val};
use super::{Callee, Machine};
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
        Val::Unknown | Val::Num(_) => SiteArg::Scalar,
        // It may be a fragment of this helper's own caller, which the callee
        // may carry around but not read.
        Val::Hidden(held) if held.iter().any(|id| path.heap[*id].lent) => {
            SiteArg::Fragment(FragmentArg(Box::new(empty_sql())))
        }
        Val::Hidden(held) => SiteArg::Hidden {
            lost: path.lost(held),
        },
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
/// only when one is a fragment it may read, or, in a run that is not strict, a
/// builder that a call which is not run could change.
fn open_object(props: &[(String, Val)], path: &Path, strict: bool) -> SiteArg {
    let mut all = Vec::new();
    let known = props
        .iter()
        .map(|(key, value)| {
            let mut held = Vec::new();
            builders_in(value, &mut held);
            let arg = nested_arg(value, path, strict).unwrap_or_else(|| {
                if strict || held.is_empty() {
                    SiteArg::Scalar
                } else {
                    let lost = path.lost(&held);
                    SiteArg::Hidden { lost }
                }
            });
            all.append(&mut held);
            (key.clone(), arg)
        })
        .collect();
    let object = SiteArg::OpenObject(known);
    if object.holds_fragment() || !strict && !all.is_empty() {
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
    /// Calls helper `name`. As a statement, a callee that could not be run is
    /// ignored when it is handed no builder and is [`Callee::Silent`], or when it
    /// is known to append to none ([`Callees::keeps_builders`]). A run that is not
    /// strict also skips one that is [`Callee::Unresolved`], and loses the text of
    /// every builder that call could append to.
    ///
    /// [`Callees::keeps_builders`]: super::Callees::keeps_builders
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
            match self.call_with(name, &values, &path, statement, mark) {
                Some(done) => out.extend(done),
                None if statement && self.callees.keeps_builders(name) => {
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
