//! Truthiness, equality, property access and test forking.

use super::super::Expr;
use super::alias::builders_in;
use super::val::{Obj, Path, Text, Val};
use super::{Machine, MAX_EMBEDDED_SQL_VARIANTS};

/// `left + right`: concatenation of known strings, or an unknown scalar.
pub(super) fn concat(left: &Val, right: &Val) -> Option<Val> {
    Some(match (left, right) {
        (Val::Str(a), Val::Str(b)) => Val::Str(Text {
            value: format!("{}{}", a.value, b.value),
            prov: None,
        }),
        (Val::Sql(_) | Val::Free | Val::Obj(_), _) | (_, Val::Sql(_) | Val::Free | Val::Obj(_)) => {
            return None
        }
        _ => Val::Plain,
    })
}

/// `Some` when the value's truthiness is known.
pub(super) fn truthiness(value: &Val) -> Option<bool> {
    match value {
        Val::Str(text) => Some(!text.value.is_empty()),
        Val::Bool(value) => Some(*value),
        Val::Num(bits) => Some(f64::from_bits(*bits) != 0.0),
        Val::Null | Val::Undef => Some(false),
        Val::Obj(_) | Val::Arr(_) | Val::Sql(_) | Val::ScalarArray => Some(true),
        Val::Unknown | Val::Scalar | Val::Plain | Val::Hidden(_) | Val::Free => None,
    }
}

/// `Some` when `left == right` is known. Only primitives are compared.
pub(super) fn equals(left: &Val, right: &Val, strict: bool) -> Option<bool> {
    let nullish = |value: &Val| matches!(value, Val::Null | Val::Undef);
    if left.is_unknown() || right.is_unknown() {
        return None;
    }
    if !strict && (nullish(left) || nullish(right)) {
        return Some(nullish(left) && nullish(right));
    }
    match (left, right) {
        (Val::Str(a), Val::Str(b)) => Some(a.value == b.value),
        (Val::Num(a), Val::Num(b)) => Some(a == b),
        (Val::Bool(a), Val::Bool(b)) => Some(a == b),
        (Val::Null, Val::Null) | (Val::Undef, Val::Undef) => Some(true),
        (Val::Obj(_) | Val::Arr(_) | Val::Sql(_) | Val::ScalarArray, _)
        | (_, Val::Obj(_) | Val::Arr(_) | Val::Sql(_) | Val::ScalarArray) => None,
        // Different primitive kinds are never strictly equal.
        _ if strict => Some(false),
        _ => None,
    }
}

/// The key under which an object keeps a [`Val::Hidden`] that was spread into it:
/// any property that is not written after it may come from there.
pub(crate) const SPREAD: &str = "...";

/// `value.property`; `None` when the access is not modelled.
pub(super) fn member(value: &Val, property: &str) -> Option<Val> {
    match value {
        Val::Obj(Obj { props, open }) => {
            let known = props.iter().rposition(|(key, _)| key == property);
            let later = &props[known.map_or(0, |index| index + 1)..];
            let spreads = later.iter().filter(|(key, _)| key == SPREAD);
            let value = known.map(|index| &props[index].1);
            Some(match value {
                _ if spreads.clone().next().is_some() => {
                    let mut held = Vec::new();
                    let values = spreads.map(|(_, value)| value).chain(value);
                    values.for_each(|value| builders_in(value, &mut held));
                    Val::Hidden(held)
                }
                Some(value) => value.clone(),
                None if *open => Val::Unknown,
                None => Val::Undef,
            })
        }
        Val::Null | Val::Undef => Some(Val::Undef),
        Val::Unknown | Val::Scalar | Val::Plain | Val::Hidden(_) | Val::Free => Some(value.clone()),
        Val::ScalarArray => Some(Val::Scalar),
        Val::Arr(items) if property == "length" => Some(Val::Num((items.len() as f64).to_bits())),
        Val::Num(_) | Val::Str(_) | Val::Bool(_) | Val::Arr(_) | Val::Sql(_) => None,
    }
}

impl Machine<'_> {
    /// Both outcomes of a test, each with the path that took it. A test on
    /// parameters only is remembered so a repeat agrees with the first.
    pub(super) fn test(&mut self, expr: &Expr, path: Path) -> Option<Vec<(Path, bool)>> {
        match expr {
            Expr::Not(inner) => Some(
                self.test(inner, path)?
                    .into_iter()
                    .map(|(path, truth)| (path, !truth))
                    .collect(),
            ),
            Expr::Eq(left, right, strict, true) => {
                let positive = Expr::Eq(left.clone(), right.clone(), *strict, false);
                Some(
                    self.test(&positive, path)?
                        .into_iter()
                        .map(|(path, truth)| (path, !truth))
                        .collect(),
                )
            }
            Expr::And(left, right) | Expr::Or(left, right) => {
                let short = matches!(expr, Expr::Or(..));
                let mut out = Vec::new();
                for (path, truth) in self.test(left, path)? {
                    if truth == short {
                        out.push((path, short));
                    } else {
                        out.extend(self.test(right, path)?);
                    }
                    // A compound of independent flags is exponential in the
                    // flags. Stop at the same live-path bound as `eval`.
                    if crate::embedded::forms_limit::over(out.len(), MAX_EMBEDDED_SQL_VARIANTS) {
                        return None;
                    }
                }
                Some(out)
            }
            // A predicate on a scalar parameter cannot mutate a local SQL
            // builder. Its unknown truth value still requires both branches.
            Expr::Call(name, args, _)
                if path.lookup(name).is_none()
                    && matches!(args.as_slice(), [Expr::Ident(arg)] if
                    matches!(path.lookup(arg), Some(Val::Scalar | Val::Str(_) | Val::Unknown))) =>
            {
                match self.eval(expr, path.clone()) {
                    Some(values) => Some(
                        values
                            .into_iter()
                            .flat_map(|(p, v)| self.settle(expr, p, &v))
                            .collect(),
                    ),
                    None => Some(self.settle(expr, path, &Val::Plain)),
                }
            }
            _ => {
                let mut out = Vec::new();
                for (path, value) in self.eval(expr, path)? {
                    out.extend(self.settle(expr, path, &value));
                }
                Some(out)
            }
        }
    }

    pub(super) fn settle(&self, expr: &Expr, path: Path, value: &Val) -> Vec<(Path, bool)> {
        if let Some(truth) = truthiness(value) {
            return vec![(path, truth)];
        }
        let key = self.key(expr);
        if let Some(truth) = key.as_deref().and_then(|key| path.decision(key)) {
            return vec![(path, truth)];
        }
        [true, false]
            .into_iter()
            .map(|truth| {
                let mut fork = path.clone();
                fork.decide(key.clone(), truth);
                (fork, truth)
            })
            .collect()
    }

    /// Identity of a test built only from parameters and literals.
    fn key(&self, expr: &Expr) -> Option<String> {
        Some(match expr {
            Expr::Ident(name) if self.params.contains(name) => name.clone(),
            Expr::Member(object, property) => member_key(&self.key(object)?, property),
            Expr::Lit(text) => format!("'{}'", text.sql),
            Expr::Bool(value) => value.to_string(),
            Expr::Null => "null".into(),
            Expr::Undefined => "undefined".into(),
            Expr::Eq(left, right, strict, false) => {
                format!(
                    "({}{}{})",
                    self.key(left)?,
                    if *strict { "===" } else { "==" },
                    self.key(right)?
                )
            }
            _ => return None,
        })
    }
}

/// Length-prefix each side so `row['account.active']` and
/// `row.account.active` do not share a decision.
pub(super) fn member_key(object: &str, property: &str) -> String {
    format!(".{}.{object}.{}.{property}", object.len(), property.len())
}
