//! Building SQL text: templates, appends, inlined fragments and binds.

use super::super::Mark;
use super::alias::may_hold_sql;
use super::val::{empty_sql, Path, Text, Val};
use super::Machine;
use crate::embedded::helpers::split::{compose, plain, Marker};
use crate::embedded::placeholders::{internal_bind, internal_placeholder};
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;

/// A spliced literal keeps the physical line map exact only when it is one
/// line and cannot forge an internal marker.
fn splice_safe(text: &str) -> bool {
    !text.contains(['\n', '\r', '\u{10FFFE}', '\u{10FFFF}'])
}

/// Whether the whole value is plain data, so a tag that also splices the
/// contents of arrays and objects can bind it without assuming a value.
fn plain_value(value: &Val) -> bool {
    !value.any(|v| match v {
        Val::Arr(_) => None,
        Val::Obj(object) if !object.open => None,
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

    pub(super) fn text_at(&self, text: String, mark: Mark) -> RecoveredSql {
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
    pub(super) fn bind(&self, mark: Mark, index: usize, parameterizes_all: bool) -> RecoveredSql {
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
    pub(super) fn fragment(&self, value: &Val, path: &Path, mark: Mark) -> Option<RecoveredSql> {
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
            Val::Unknown
            | Val::Scalar
            | Val::TypeName
            | Val::Typed(_)
            | Val::Plain
            | Val::Hidden(_)
            | Val::Free => None,
            Val::Bool(_) | Val::Num(_) | Val::Null | Val::Undef => None,
            Val::Obj(_) | Val::Arr(_) | Val::ScalarArray => None,
        }
    }

    /// What a tag that inlines fragments writes for `value`. `None` when the
    /// value may be or hold a fragment whose text is not known. A relation
    /// position keeps identifier text: PostgreSQL cannot bind a relation name.
    /// `proven` is the hole's own proof that it is not SQL
    /// (`Machine::proven_not_sql`): only then may an unknown value bind.
    pub(super) fn spliced(
        &self,
        value: &Val,
        path: &Path,
        mark: Mark,
        index: usize,
        relation: bool,
        proven: bool,
    ) -> Option<RecoveredSql> {
        match value {
            Val::Sql(_) => return self.fragment(value, path, mark),
            Val::Hidden(_) | Val::Free => return None,
            // The tag also writes the fragments of an array or object. A value
            // proven not to be SQL is bound; an unknown or merely non-builder
            // one may still be SQL.
            Val::Arr(_) | Val::Obj(_) if may_hold_sql(value) => return None,
            Val::Arr(_) | Val::Obj(_) if self.strict && !proven && !plain_value(value) => {
                return None
            }
            Val::Unknown | Val::Plain if self.strict && !proven => return None,
            Val::Unknown
            | Val::Scalar
            | Val::TypeName
            | Val::Typed(_)
            | Val::Plain
            | Val::Arr(_)
            | Val::Obj(_)
            | Val::ScalarArray => {}
            Val::Str(_) | Val::Bool(_) | Val::Num(_) | Val::Null | Val::Undef => {}
        }
        Some(self.bind(mark, index, (plain_value(value) || proven) && !relation))
    }

    /// Interleaves `pieces` with `parts`; `None` unless counts line up.
    pub(super) fn weave(
        &self,
        pieces: &[RecoveredSql],
        parts: Vec<RecoveredSql>,
    ) -> Option<RecoveredSql> {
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
}

impl super::super::Program {
    /// A fresh parameterizing tag cannot observe any earlier builder edits.
    /// Initializers and holes can throw, but on every path reaching the
    /// executor they only supply data. Do not infer effects on other values.
    pub fn bound_return(&self) -> Option<RecoveredSql> {
        use super::super::{Expr, Stmt};
        let (Stmt::Return(Some(Expr::Sql(pieces, holes, true)), _), setup) =
            self.body.split_last()?
        else {
            return None;
        };
        if !setup
            .iter()
            .all(|stmt| matches!(stmt, Stmt::Let(..) | Stmt::Destructure(_)))
        {
            return None;
        }
        let mut parts = Vec::with_capacity(pieces.len() + holes.len());
        let (first, rest) = pieces.split_first()?;
        parts.push(first.clone());
        for (index, ((_, mark), piece)) in holes.iter().zip(rest).enumerate() {
            parts.push(plain(
                internal_bind(index + 1),
                Marker {
                    line: mark.line,
                    path: None,
                    origin: mark.origin,
                },
            ));
            parts.push(piece.clone());
        }
        compose(parts)
    }
}
