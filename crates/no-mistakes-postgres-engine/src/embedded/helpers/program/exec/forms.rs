//! Compound-expression evaluation: one helper per `Expr` kind, so `eval`
//! stays a flat dispatch.

use super::super::{silent, Entry, Expr};
use super::ops::{concat, equals, truthiness, SPREAD};
use super::val::{Obj, Path, Val};
use super::Machine;

mod member;
mod sql_choice;

type Forks = Vec<(Path, Val)>;

impl Machine<'_> {
    pub(super) fn eval_array(&mut self, elements: &[Expr], path: Path) -> Option<Forks> {
        let exprs: Vec<&Expr> = elements.iter().collect();
        Some(
            self.eval_all(&exprs, path)?
                .into_iter()
                .map(|(path, values)| (path, Val::Arr(values.into())))
                .collect(),
        )
    }

    pub(super) fn eval_cond(
        &mut self,
        test: &Expr,
        then: &Expr,
        otherwise: &Expr,
        path: Path,
    ) -> Option<Forks> {
        let mut out = Vec::new();
        for (path, truth) in self.sql_choice(test, then, otherwise, path)? {
            out.extend(self.eval(if truth { then } else { otherwise }, path)?);
        }
        Some(out)
    }

    /// `&&` (`short` false) and `||` (`short` true).
    pub(super) fn eval_logic(
        &mut self,
        left: &Expr,
        right: &Expr,
        short: bool,
        path: Path,
    ) -> Option<Forks> {
        let mut out = Vec::new();
        for (path, value) in self.eval(left, path)? {
            match truthiness(&value) {
                Some(truth) if truth == short => out.push((path, value)),
                Some(_) => out.extend(self.eval(right, path)?),
                None => {
                    // Unknown left side forks, remembering the branch for repeat tests.
                    for (path, truth) in self.settle(left, path, &value) {
                        if truth == short {
                            out.push((path, self.unknown(&[&value])));
                        } else {
                            out.extend(self.eval(right, path)?);
                        }
                    }
                }
            }
        }
        Some(out)
    }

    pub(super) fn eval_nullish(&mut self, left: &Expr, right: &Expr, path: Path) -> Option<Forks> {
        let mut out = Vec::new();
        for (path, value) in self.eval(left, path)? {
            match value {
                Val::Null | Val::Undef => out.extend(self.eval(right, path)?),
                Val::Unknown | Val::Scalar | Val::Plain | Val::Hidden(_) => {
                    let forks = self.eval(right, path.clone())?;
                    out.extend(self.nullish_unknown(&value, forks, path));
                }
                // The fallback may run, and a strict run cannot leave out what it does.
                Val::Free if self.strict && !silent::expr(right) => return None,
                // Free is not a bound value, so the fallback is not published.
                Val::Free => out.push((path, value)),
                Val::Str(_) | Val::Bool(_) | Val::Num(_) | Val::TypeName | Val::Typed(_) => {
                    out.push((path, value));
                }
                Val::Obj(_) | Val::Arr(_) | Val::Sql(_) | Val::ScalarArray => {
                    out.push((path, value));
                }
            }
        }
        Some(out)
    }

    pub(super) fn eval_not(&mut self, inner: &Expr, path: Path) -> Option<Forks> {
        Some(
            self.eval(inner, path)?
                .into_iter()
                .map(|(path, value)| {
                    (
                        path,
                        truthiness(&value).map_or(Val::Plain, |t| Val::Bool(!t)),
                    )
                })
                .collect(),
        )
    }

    pub(super) fn eval_eq(
        &mut self,
        left: &Expr,
        right: &Expr,
        strict: bool,
        negate: bool,
        path: Path,
    ) -> Option<Forks> {
        let mut out = Vec::new();
        for (path, values) in self.eval_all(&[left, right], path)? {
            let known = equals(&values[0], &values[1], strict);
            out.push((path, known.map_or(Val::Plain, |eq| Val::Bool(eq != negate))));
        }
        Some(out)
    }

    pub(super) fn eval_add(&mut self, left: &Expr, right: &Expr, path: Path) -> Option<Forks> {
        let mut out = Vec::new();
        for (path, values) in self.eval_all(&[left, right], path)? {
            out.push((path, concat(&values[0], &values[1])?));
        }
        Some(out)
    }

    pub(super) fn eval_object(&mut self, entries: &[Entry], path: Path) -> Option<Forks> {
        let exprs: Vec<&Expr> = entries
            .iter()
            .map(|entry| match entry {
                Entry::Prop(_, value) | Entry::Spread(value) => value,
            })
            .collect();
        let mut out = Vec::new();
        for (path, values) in self.eval_all(&exprs, path)? {
            let mut object = Obj {
                props: Default::default(),
                open: false,
            };
            for (entry, value) in entries.iter().zip(values) {
                match (entry, value) {
                    (Entry::Prop(key, _), value) => {
                        std::sync::Arc::make_mut(&mut object.props).push((key.clone(), value));
                    }
                    (Entry::Spread(_), Val::Obj(inner)) => {
                        if inner.open {
                            self.unknown_props(&mut object);
                        }
                        std::sync::Arc::make_mut(&mut object.props).extend_from_slice(&inner.props);
                        object.open |= inner.open;
                    }
                    (Entry::Spread(_), Val::Null | Val::Undef) => {}
                    (Entry::Spread(_), Val::Unknown | Val::Scalar | Val::Typed(_) | Val::Plain) => {
                        self.unknown_props(&mut object);
                    }
                    (Entry::Spread(_), value @ Val::Hidden(_)) => {
                        self.unknown_props(&mut object);
                        std::sync::Arc::make_mut(&mut object.props)
                            .push((SPREAD.to_string(), value));
                    }
                    (
                        Entry::Spread(_),
                        Val::Str(_) | Val::Bool(_) | Val::Num(_) | Val::TypeName,
                    ) => return None,
                    (
                        Entry::Spread(_),
                        Val::Free | Val::Arr(_) | Val::Sql(_) | Val::ScalarArray,
                    ) => return None,
                }
            }
            out.push((path, Val::Obj(object)));
        }
        Some(out)
    }

    /// Unknown `left ?? right`: keeps left path, collapsing non-SQL right sides.
    fn nullish_unknown(&self, left: &Val, forks: Forks, path: Path) -> Forks {
        let holds_sql = forks.iter().any(|(_, value)| matches!(value, Val::Sql(_)));
        let mut kept = Vec::with_capacity(forks.len() + 1);
        if holds_sql || forks.iter().all(|(right, _)| *right != path) {
            kept.push((path, left.clone()));
        }
        kept.extend(forks.into_iter().map(|(right, value)| {
            let value = if holds_sql {
                value
            } else {
                self.unknown(&[left, &value])
            };
            (right, value)
        }));
        kept
    }
}
