//! `list.map((item) => `..${item}..`).join('sep')`. The callback may only
//! paste the member. An imported list's text waits for its members.
mod paster;
use super::{Expression, Recovered, ScopeVisitor};
use crate::embedded::walk::closed_values::domains::deferred::List;
use crate::embedded::ImportedLiterals;
use oxc_ast::ast::Argument;
pub(in crate::embedded::walk) use paster::Paster;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Join {
    pub(super) list: List,
    paster: Paster,
    separator: String,
    start: u32,
    line: u32,
}

pub(super) fn classify(visitor: &ScopeVisitor<'_>, expr: &Expression<'_>) -> Option<Join> {
    let (list, callback, separator, start) = paster::mapped_join(expr)?;
    let Argument::ArrowFunctionExpression(callback) = callback else {
        return None;
    };
    Some(Join {
        paster: visitor.paster(callback)?,
        list: visitor.imported_list(list)?,
        separator,
        start,
        line: no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line(
            visitor.source,
            start as usize,
        ),
    })
}

impl Join {
    /// The joined text, or `None` while the list's members stay unproven.
    pub(super) fn render(&self, imports: &ImportedLiterals) -> Option<Recovered> {
        let values = self.list.resolve(imports)?;
        if values.len() > super::LIMIT {
            return None;
        }
        self.paster
            .join(&values, &self.separator, self.start, self.line)
    }
}
