//! Count independent decisions before materializing any SQL. A projection
//! and a conditional over the same row both use the same mixed-radix digit,
//! while independent optional SQL clauses multiply cleanly within the cap.
use super::clauses::recover_optional_hole;
use super::{piece, unwrap_ts_wrappers, Expression, GetSpan, Recovered, ScopeVisitor};
use crate::embedded::walk::closed_values::domains::deferred::List;
use crate::embedded::{EmbeddedSqlCall, EmbeddedSqlKind, ImportKind};
use no_mistakes_ts_facts::derived_arrays::StrPart;
mod branch;
mod render;
mod resolve;
use branch::{parse_branch, Branch};
use resolve::record_failure;

const LIMIT: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Template {
    pieces: Vec<Recovered>,
    inputs: Vec<Input>,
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
}

impl Input {
    fn is_domain(&self) -> bool {
        matches!(self, Self::Domain(_) | Self::DomainBranch { .. })
    }

    fn is_deferred(&self) -> bool {
        match self {
            Self::Domain(hole) => hole.column.is_deferred(),
            Self::DomainBranch { columns, .. } => columns.iter().any(DomainColumn::is_deferred),
            Self::Clause(_) => false,
        }
    }
}

impl DomainColumn {
    fn is_deferred(&self) -> bool {
        self.list.is_some() || self.deferred_values.is_some()
    }

    fn collect_requests(&self, uses: &mut Vec<(String, ImportKind)>) {
        if let Some(list) = &self.list {
            uses.push((list.name.clone(), list.kind));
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
        return false;
    };
    let mut inputs = Vec::new();
    let mut deferred_failure = None;
    for expr in &template.expressions {
        let Some(input) = classify_hole(visitor, expr, &mut deferred_failure) else {
            record_failure(visitor, expr, call);
            return false;
        };
        inputs.push(input);
    }
    if !inputs.iter().any(Input::is_domain) {
        return false;
    }
    if let Some(reason) = deferred_failure {
        call.identifier_failure = Some(reason);
    }
    let pieces = template
        .quasis
        .iter()
        .map(|q| piece::quasi(visitor, q))
        .collect();
    let template = Template { pieces, inputs };
    if template.inputs.iter().any(Input::is_deferred) {
        call.deferred_template = Some(Box::new(template));
        return false;
    }
    template.render(call, &Default::default())
}

fn classify_hole(
    visitor: &ScopeVisitor<'_>,
    expr: &Expression<'_>,
    deferred_failure: &mut Option<String>,
) -> Option<Input> {
    if let Expression::ConditionalExpression(cond) = unwrap_ts_wrappers(expr) {
        if let Some((id, columns, branch)) = parse_branch(visitor, cond) {
            if columns.iter().any(|c| c.list.is_some()) && deferred_failure.is_none() {
                *deferred_failure = visitor.missing_identifier(&cond.test);
            }
            return Some(Input::DomainBranch {
                id,
                columns,
                branch: Box::new(branch),
            });
        }
    } else if let Some((id, column)) = resolve_domain_column(visitor, expr) {
        if column.list.is_some() && deferred_failure.is_none() {
            *deferred_failure = visitor.missing_identifier(expr);
        }
        let start = expr.span().start;
        let base = piece::member(visitor, None, start, "");
        return Some(Input::Domain(Box::new(DomainHole {
            id,
            start,
            base,
            column,
        })));
    }
    recover_optional_hole(visitor, expr).map(Input::Clause)
}

impl Template {
    pub(in crate::embedded::walk) fn requests(&self, uses: &mut Vec<(String, ImportKind)>) {
        for input in &self.inputs {
            match input {
                Input::Domain(hole) => hole.column.collect_requests(uses),
                Input::DomainBranch { columns, .. } => {
                    columns.iter().for_each(|c| c.collect_requests(uses));
                }
                Input::Clause(_) => {}
            }
        }
    }
}
