//! A map callback can paste the member and choose literal text with `i === 0`
//! before joining the results. Imported lists wait for their members to resolve.
mod paster;
use super::{Expression, Recovered, ScopeVisitor};
use crate::embedded::walk::closed_values::domains::deferred::List;
use crate::embedded::walk::closed_values::domains::subsets::Local;
use crate::embedded::ImportedLiterals;
use oxc_ast::ast::Argument;
pub(in crate::embedded::walk) use paster::{mapped_join, Paster};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Join {
    pub(super) list: List,
    paster: Paster,
    pub(super) subset: Option<u32>,
    separator: String,
    start: u32,
    line: u32,
}

#[derive(Clone)]
pub(in crate::embedded::walk) struct Mapping {
    list: List,
    paster: Paster,
    subset: Option<u32>,
}

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn mapping(&self, expr: &Expression<'_>) -> Option<Mapping> {
        let (list, callback) = paster::mapping(expr)?;
        let (list, subset) = match self.local_value(list) {
            Some(Local::Imported(start, source)) => (source.as_ref().clone(), Some(*start)),
            _ => (self.imported_list(list)?, None),
        };
        let paster = match callback {
            Argument::ArrowFunctionExpression(arrow) => self.paster(arrow)?,
            Argument::Identifier(id) => match self.local_value(&id.name)? {
                Local::Paster(p) => p.clone(),
                _ => return None,
            },
            _ => return None,
        };
        Some(Mapping {
            list,
            subset,
            paster,
        })
    }
}

pub(super) fn classify(visitor: &ScopeVisitor<'_>, expr: &Expression<'_>) -> Option<Join> {
    let (object, separator, start) = paster::join_parts(expr)?;
    let mapping = match object {
        Expression::Identifier(id) => match visitor.local_value(&id.name)? {
            Local::Mapped(until, mapping) if id.span.start < *until => mapping.as_ref().clone(),
            _ => return None,
        },
        _ => visitor.mapping(object)?,
    };
    Some(Join {
        list: mapping.list,
        subset: mapping.subset,
        paster: mapping.paster,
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

impl Join {
    pub(super) fn alternatives(&self, imports: &ImportedLiterals) -> Option<Vec<Recovered>> {
        let id = self.subset?;
        let values = self.list.resolve(imports)?;
        if values.len() > super::LIMIT {
            return None;
        }
        // A nonempty selector outside the imported list keeps no rows.
        let mut selections = vec![values.clone(), Vec::new()];
        for value in &values {
            if value.is_empty() {
                continue;
            }
            let matching = values.iter().filter(|v| *v == value).cloned().collect();
            if !selections.contains(&matching) {
                selections.push(matching);
            }
        }
        selections
            .iter()
            .enumerate()
            .map(|(i, members)| {
                let mut text = self
                    .paster
                    .join(members, &self.separator, self.start, self.line)?;
                text.choices.push((u64::from(id) | (1 << 63), i as u32));
                Some(text)
            })
            .collect()
    }
}
