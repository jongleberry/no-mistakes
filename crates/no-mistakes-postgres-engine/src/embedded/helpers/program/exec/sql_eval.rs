use super::super::{Expr, Mark};
use super::val::{empty_sql, Path, Text, Val};
use super::Machine;
use crate::embedded::helpers::split::compose;
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;
use crate::embedded::MAX_EMBEDDED_SQL_VARIANTS;

impl Machine<'_> {
    /// An untagged template: each interpolation must be a literal string.
    pub(super) fn eval_template(
        &mut self,
        pieces: &[RecoveredSql],
        holes: &[(Expr, Mark)],
        path: Path,
    ) -> Option<Vec<(Path, Val)>> {
        let exprs: Vec<&Expr> = holes.iter().map(|(expr, _)| expr).collect();
        let mut out = Vec::new();
        for (path, values) in self.eval_all(&exprs, path)? {
            let mut parts = Vec::with_capacity(values.len());
            for (value, (_, mark)) in values.iter().zip(holes) {
                let Val::Str(text) = value else { return None };
                // A single line can be pinned to the hole. For multiple
                // lines retain the literal's exact positions or abstain.
                let part = self.plain_text(&text.value, *mark).or_else(|| {
                    if text.value.contains(['\u{10FFFE}', '\u{10FFFF}']) {
                        return None;
                    }
                    text.prov.clone()
                })?;
                parts.push(part);
            }
            let text = self.weave(pieces, parts)?;
            let value = Val::Str(Text {
                value: text.sql.clone(),
                prov: Some(text),
            });
            out.push((path, value));
        }
        Some(out)
    }

    /// `target.append(arg)`: raw text or an inlined fragment, in place.
    pub(super) fn eval_append(
        &mut self,
        target: &Expr,
        arg: &Expr,
        mark: Mark,
        path: Path,
    ) -> Option<Vec<(Path, Val)>> {
        let mut out = Vec::new();
        for (path, values) in self.eval_all(&[target, arg], path)? {
            let [Val::Sql(id), value] = values.as_slice() else {
                return None;
            };
            if path.heap[*id].lent {
                return None;
            }
            let part = self.fragment(value, &path, mark)?;
            let mut path = path;
            let base = std::mem::replace(&mut path.heap[*id].text, empty_sql());
            path.heap[*id].text = compose([base, part]).unwrap_or_else(empty_sql);
            out.push((path, Val::Sql(*id)));
        }
        Some(out)
    }
    /// A trusted-tag template: scalars bind, builders inline.
    ///
    /// Each hole decides alone. A hole binds when the run reads a value proven
    /// not to be SQL, or when its own expression is proven without one: a
    /// proven scalar constant, or a calculation or template string over proven
    /// scalars. Without that proof, failed evaluation ends the run. An evaluated
    /// unknown binds if `parameterizes_all` is set or the run is non-strict.
    /// Otherwise an unproven unknown could splice SQL and ends the run.
    pub(super) fn eval_sql(
        &mut self,
        pieces: &[RecoveredSql],
        holes: &[(Expr, Mark)],
        path: Path,
        parameterizes_all: bool,
    ) -> Option<Vec<(Path, Val)>> {
        let mut states = vec![(path, Vec::with_capacity(holes.len()))];
        for (expr, _) in holes {
            let mut next = Vec::new();
            for (path, done) in states {
                let input = path.clone();
                match self.eval(expr, input) {
                    Some(forks) => {
                        for (path, value) in forks {
                            let mut done = done.clone();
                            done.push(Some(value));
                            next.push((path, done));
                        }
                    }
                    None => {
                        if !self.proven_not_sql(expr, &path) {
                            return None;
                        }
                        let mut done = done;
                        done.push(None);
                        next.push((path, done));
                    }
                }
            }
            if crate::embedded::forms_limit::over(next.len(), MAX_EMBEDDED_SQL_VARIANTS) {
                return None;
            }
            states = next;
        }
        let mut out = Vec::new();
        for (mut path, values) in states {
            let mut parts = Vec::with_capacity(values.len());
            let mut prefix = pieces
                .first()
                .map_or_else(String::new, |piece| piece.sql.clone());
            for (index, (value, (expr, mark))) in values.iter().zip(holes).enumerate() {
                let relation = !crate::embedded::helpers::sentinel::value_position(&prefix);
                let proven = self.proven_not_sql(expr, &path);
                let part = if parameterizes_all {
                    self.bind(*mark, index + 1, true)
                } else {
                    match value {
                        Some(value) => {
                            self.spliced(value, &path, *mark, index + 1, relation, proven)?
                        }
                        None => self.bind(*mark, index + 1, !relation),
                    }
                };
                prefix.push_str(&part.sql);
                if let Some(piece) = pieces.get(index + 1) {
                    prefix.push_str(&piece.sql);
                }
                parts.push(part);
            }
            let text = self.weave(pieces, parts)?;
            let value = path.new_builder(text, None);
            out.push((path, value));
        }
        Some(out)
    }

    /// Whether the expression is proven not to be SQL: a literal, an imported
    /// scalar constant, a name the run already holds as scalar data, or a
    /// calculation, comparison or template string over only such parts. A hole
    /// proven this way binds even when the run cannot evaluate it.
    fn proven_not_sql(&mut self, expr: &Expr, path: &Path) -> bool {
        match expr {
            Expr::Lit(_)
            | Expr::Bool(_)
            | Expr::Null
            | Expr::Num
            | Expr::Number(_)
            | Expr::Typeof(_) => true,
            Expr::Ident(name) => match path.lookup(name) {
                Some(value) => scalar_data(value),
                None => self.callees.scalar_constant(name),
            },
            Expr::Template(_, holes) => {
                let mut proven = true;
                for (part, _) in holes {
                    proven = proven && self.proven_not_sql(part, path);
                }
                proven
            }
            Expr::Add(left, right) => {
                self.proven_not_sql(left, path) && self.proven_not_sql(right, path)
            }
            Expr::ReadOnly(parts) => {
                let mut proven = true;
                for part in parts {
                    proven = proven && self.proven_not_sql(part, path);
                }
                proven
            }
            _ => false,
        }
    }
}

/// A value that can never be or hold SQL: scalar data, or an array whose
/// elements are all scalar data. The array still binds as one value, unlike
/// a container with an unknown or SQL-holding element.
fn scalar_data(value: &Val) -> bool {
    !value.any(|v| match v {
        Val::Arr(_) => None,
        Val::Scalar
        | Val::TypeName
        | Val::Typed(_)
        | Val::Str(_)
        | Val::Bool(_)
        | Val::Num(_)
        | Val::Null
        | Val::Undef
        | Val::ScalarArray => Some(false),
        _ => Some(true),
    })
}
