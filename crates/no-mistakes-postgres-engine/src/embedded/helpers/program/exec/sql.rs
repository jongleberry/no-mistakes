//! Building SQL text: templates, appends, inlined fragments and binds.

use super::super::{Expr, Mark};
use super::alias::may_hold_sql;
use super::val::{empty_sql, Path, Text, Val};
use super::Machine;
use crate::embedded::helpers::split::{compose, plain, Marker};
use crate::embedded::placeholders::{internal_bind, internal_placeholder};
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;
use crate::embedded::MAX_EMBEDDED_SQL_VARIANTS;

/// A spliced literal keeps the physical line map exact only when it is one
/// line and cannot forge an internal marker.
fn splice_safe(text: &str) -> bool {
    !text.contains(['\n', '\r', '\u{10FFFE}', '\u{10FFFF}'])
}

/// Whether the whole value is plain data, so a tag that also splices the
/// contents of arrays and objects can bind it without assuming a value.
fn plain_value(value: &Val) -> bool {
    match value {
        Val::Arr(items) => items.iter().all(plain_value),
        Val::Obj(object) => {
            !object.open && object.props.iter().all(|(_, value)| plain_value(value))
        }
        Val::Scalar | Val::Str(_) | Val::Bool(_) | Val::Num(_) | Val::Null | Val::Undef => true,
        Val::Sql(_) | Val::Unknown | Val::Plain | Val::Hidden(_) | Val::Free => false,
    }
}

impl Machine<'_> {
    pub(super) fn stamped(&self, text: &RecoveredSql) -> RecoveredSql {
        match self.stamp {
            Some(path) => text.clone().with_source_file(path),
            None => text.clone(),
        }
    }

    /// `value` as SQL text that reads from the expression at `mark`.
    pub(super) fn plain_text(&self, value: &str, mark: Mark) -> Option<RecoveredSql> {
        splice_safe(value).then(|| self.text_at(value.to_string(), mark))
    }

    fn text_at(&self, text: String, mark: Mark) -> RecoveredSql {
        plain(
            text,
            Marker {
                line: mark.line,
                path: self.stamp.map(|path| path.to_path_buf()),
                origin: mark.origin,
            },
        )
    }

    /// The placeholder a bound value leaves in the text.
    fn bind(&self, mark: Mark, index: usize, parameterizes_all: bool) -> RecoveredSql {
        self.text_at(
            if parameterizes_all {
                internal_bind(index)
            } else {
                internal_placeholder(index)
            },
            mark,
        )
    }

    /// The text a value contributes when appended or inlined as SQL.
    fn fragment(&self, value: &Val, path: &Path, mark: Mark) -> Option<RecoveredSql> {
        match value {
            Val::Str(Text {
                prov: Some(prov), ..
            }) => Some(prov.clone()),
            Val::Str(text) => self.plain_text(&text.value, mark),
            // A caller-owned builder's content is not visible to the helper.
            Val::Sql(id) => {
                let heap = &path.heap[*id];
                (heap.param.is_none() && !heap.lost).then(|| heap.text.clone())
            }
            Val::Unknown | Val::Scalar | Val::Plain | Val::Hidden(_) | Val::Free => None,
            Val::Bool(_) | Val::Num(_) | Val::Null | Val::Undef => None,
            Val::Obj(_) | Val::Arr(_) => None,
        }
    }

    /// What a tag that inlines fragments writes for `value`. `None` when the
    /// value may be or hold a fragment whose text is not known. A relation
    /// position keeps identifier text: PostgreSQL cannot bind a relation name.
    /// A template whose imported holes are plain values had fixed text before
    /// helper programs ran, so there an unknown value was a bound value then
    /// and binds now.
    fn spliced(
        &self,
        value: &Val,
        path: &Path,
        mark: Mark,
        index: usize,
        relation: bool,
        legacy: bool,
    ) -> Option<RecoveredSql> {
        match value {
            Val::Sql(_) => return self.fragment(value, path, mark),
            Val::Hidden(_) | Val::Free => return None,
            // The tag also writes the fragments of an array or object. A value
            // proven not to be SQL is bound; an unknown or merely non-builder
            // one may still be SQL.
            Val::Arr(_) | Val::Obj(_) if may_hold_sql(value) => return None,
            Val::Arr(_) | Val::Obj(_) if self.strict && !legacy && !plain_value(value) => {
                return None
            }
            Val::Unknown | Val::Plain if self.strict && !legacy => return None,
            Val::Unknown | Val::Scalar | Val::Plain | Val::Arr(_) | Val::Obj(_) => {}
            Val::Str(_) | Val::Bool(_) | Val::Num(_) | Val::Null | Val::Undef => {}
        }
        Some(self.bind(mark, index, (plain_value(value) || legacy) && !relation))
    }

    /// Interleaves `pieces` with `parts`; `None` unless counts line up.
    fn weave(&self, pieces: &[RecoveredSql], parts: Vec<RecoveredSql>) -> Option<RecoveredSql> {
        let mut woven = Vec::with_capacity(pieces.len() * 2);
        let mut parts = parts.into_iter();
        for (index, piece) in pieces.iter().enumerate() {
            if index > 0 {
                woven.push(parts.next()?);
            }
            woven.push(self.stamped(piece));
        }
        Some(compose(woven).unwrap_or_else(empty_sql))
    }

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
                parts.push(self.plain_text(&text.value, *mark)?);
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

    /// A trusted-tag template: scalars bind, builders inline.
    ///
    /// A template with a hole naming an imported constant that the export
    /// decision reads as a plain value had fixed text before helper programs
    /// ran, and every other hole of it was a bound value there. Such a
    /// template keeps that reading: an unknown value, a calculation or an
    /// opaque expression binds instead of failing the run, while a proven
    /// fragment still inlines.
    pub(super) fn eval_sql(
        &mut self,
        pieces: &[RecoveredSql],
        holes: &[(Expr, Mark)],
        path: Path,
        parameterizes_all: bool,
    ) -> Option<Vec<(Path, Val)>> {
        let legacy = !parameterizes_all
            && holes.iter().any(|(expr, _)| match expr {
                Expr::Ident(name) if path.lookup(name).is_none() => {
                    self.callees.scalar_constant(name)
                }
                _ => false,
            });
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
                    None if legacy => {
                        let mut done = done;
                        done.push(None);
                        next.push((path, done));
                    }
                    None => return None,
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
            for (index, (value, (_, mark))) in values.iter().zip(holes).enumerate() {
                let relation =
                    crate::embedded::helpers::sentinel::in_relation_slot(&prefix, prefix.len());
                let part = if parameterizes_all {
                    self.bind(*mark, index + 1, true)
                } else {
                    match value {
                        Some(value) => {
                            self.spliced(value, &path, *mark, index + 1, relation, legacy)?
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
}
