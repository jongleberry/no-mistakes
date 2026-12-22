//! Count independent decisions before materializing any SQL. A projection
//! and a conditional over the same row both use the same mixed-radix digit,
//! while independent optional SQL clauses multiply cleanly within the cap.
use super::{piece, unwrap_ts_wrappers, Expression, GetSpan, Recovered, ScopeVisitor};
use crate::embedded::walk::closed_values::domains::deferred::List;
use crate::embedded::{EmbeddedSqlCall, EmbeddedSqlKind, ImportKind};
use no_mistakes_ts_facts::derived_arrays::StrPart;
use oxc_ast::ast::TemplateLiteral;
mod branch;
mod choice;
mod holes;
pub(in crate::embedded::walk) mod join;
mod render;
mod resolve;
use branch::{parse_branch, Branch};
use holes::classify_holes;
use resolve::record_failure;

const LIMIT: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Template {
    pieces: Vec<Recovered>,
    inputs: Vec<Input>,
    /// The other arm of `flag ? `..` : `..``, when one arm waits for an import.
    alternate: Option<Box<Template>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct DomainColumn {
    name: String,
    values: Vec<String>,
    deferred_values: Option<Vec<Vec<StrPart>>>,
    allow_empty: bool,
    count: usize,
    typed: bool,
    list: Option<List>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct DomainHole {
    id: u32,
    start: u32,
    base: Recovered,
    column: DomainColumn,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Input {
    Domain(Box<DomainHole>),
    DomainBranch {
        id: u32,
        columns: Vec<DomainColumn>,
        branch: Box<Branch>,
    },
    Clause(Vec<Recovered>),
    Join(Box<join::Join>),
}

impl Input {
    fn is_domain(&self) -> bool {
        matches!(self, Self::Domain(_) | Self::DomainBranch { .. })
    }

    /// Whether the hole alone is reason to rebuild the statement.
    fn expands(&self) -> bool {
        self.is_domain() || matches!(self, Self::Join(_))
    }

    fn is_deferred(&self) -> bool {
        match self {
            Self::Domain(hole) => hole.column.is_deferred(),
            Self::DomainBranch { columns, .. } => columns.iter().any(DomainColumn::is_deferred),
            Self::Clause(_) => false,
            Self::Join(_) => true,
        }
    }
}

impl DomainColumn {
    fn is_deferred(&self) -> bool {
        self.list.is_some() || self.deferred_values.is_some()
    }

    fn collect_requests(&self, uses: &mut Vec<(String, ImportKind)>) {
        if let Some(list) = &self.list {
            for name in list.records.iter().flat_map(|record| record.imports()) {
                uses.push((name.to_owned(), list.kind));
            }
            if list.records.is_empty() {
                uses.push((list.name.clone(), list.kind));
            }
        }
        if let Some(deferred) = &self.deferred_values {
            for part in deferred.iter().flatten() {
                if let StrPart::Import(name) = part {
                    uses.push((name.clone(), ImportKind::Const));
                }
            }
        }
    }
}

pub(super) fn resolve_domain_column(
    visitor: &ScopeVisitor<'_>,
    target: &Expression<'_>,
) -> Option<(u32, DomainColumn)> {
    let span = target.span();
    let name = visitor.source[span.start as usize..span.end as usize].to_owned();
    if let Some(c) = visitor.domain_column(target) {
        let col = DomainColumn {
            name,
            values: c.values,
            deferred_values: c.deferred,
            allow_empty: c.allow_empty,
            count: c.count,
            typed: c.typed,
            list: None,
        };
        Some((c.id, col))
    } else if let Some((id, list)) = visitor.deferred_column(target) {
        let col = DomainColumn {
            name,
            values: Vec::new(),
            deferred_values: None,
            allow_empty: false,
            count: 0,
            typed: list.find.is_none(),
            list: Some(list),
        };
        Some((id, col))
    } else {
        None
    }
}

pub(in crate::embedded::walk) fn expand(
    visitor: &ScopeVisitor<'_>,
    arg: &Expression<'_>,
    call: &mut EmbeddedSqlCall,
) -> bool {
    let Expression::TemplateLiteral(template) = unwrap_ts_wrappers(arg) else {
        choice::defer(visitor, arg, call);
        return false;
    };
    let mut deferred_failure = None;
    let inputs = match classify_holes(visitor, template, &mut deferred_failure) {
        Ok(inputs) => inputs,
        Err(expr) => {
            record_failure(visitor, expr, call);
            return false;
        }
    };
    if !inputs.iter().any(Input::expands) {
        return false;
    }
    if let Some(reason) = deferred_failure {
        call.identifier_failure = Some(reason);
    }
    let template = Template::new(visitor, template, inputs);
    if template.is_deferred() {
        call.deferred_template = Some(Box::new(template));
        return false;
    }
    template.render(call, &Default::default())
}

impl Template {
    fn new(visitor: &ScopeVisitor<'_>, literal: &TemplateLiteral<'_>, inputs: Vec<Input>) -> Self {
        let pieces = literal
            .quasis
            .iter()
            .map(|q| piece::quasi(visitor, q))
            .collect();
        Self {
            pieces,
            inputs,
            alternate: None,
        }
    }

    fn is_deferred(&self) -> bool {
        self.inputs.iter().any(Input::is_deferred)
            || self.alternate.as_ref().is_some_and(|arm| arm.is_deferred())
    }

    pub(in crate::embedded::walk) fn requests(&self, uses: &mut Vec<(String, ImportKind)>) {
        if let Some(alternate) = &self.alternate {
            alternate.requests(uses);
        }
        for input in &self.inputs {
            match input {
                Input::Domain(hole) => hole.column.collect_requests(uses),
                Input::DomainBranch { columns, .. } => {
                    columns.iter().for_each(|c| c.collect_requests(uses));
                }
                Input::Join(join) => uses.push((join.list.name.clone(), join.list.kind)),
                Input::Clause(_) => {}
            }
        }
    }
}
