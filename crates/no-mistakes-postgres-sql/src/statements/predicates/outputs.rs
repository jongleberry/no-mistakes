use super::output_labels::strict_derived_columns;
use crate::erased_visit::VisitErased;
use crate::idents::ident_key;
use sqlparser::ast::{Expr, InTarget, TableFactor, Visitor};
use std::ops::ControlFlow;

#[derive(Default)]
pub(in crate::statements::predicates) struct FromOutputs {
    items: Vec<FromOutput>,
    opaque: bool,
}

impl FromOutputs {
    pub(in crate::statements::predicates) fn base(&mut self, index: usize, columns: &[String]) {
        if columns.is_empty() {
            self.opaque = true;
            return;
        }
        self.items.push(FromOutput {
            owner: OutputOwner::Instance(index),
            columns: columns.to_vec(),
            qualifier: None,
            row_dependent: false,
        });
    }

    pub(in crate::statements::predicates) fn factor(&mut self, factor: &TableFactor) {
        let Some(columns) = factor_columns(factor) else {
            self.opaque = true;
            return;
        };
        self.items.push(FromOutput {
            owner: OutputOwner::NonBase,
            columns,
            qualifier: super::super::factor_qualifier(factor),
            row_dependent: row_dependent(factor),
        });
    }

    pub(in crate::statements::predicates) fn opaque(&mut self) {
        self.opaque = true;
    }

    pub(in crate::statements::predicates) fn item_count(&self) -> usize {
        self.items.len()
    }

    pub(in crate::statements::predicates) fn truncate(&mut self, len: usize) {
        self.items.truncate(len);
    }

    pub(in crate::statements::predicates) fn row_dependent_qualifier(
        &self,
        qualifier: &str,
    ) -> bool {
        self.items
            .iter()
            .any(|output| output.row_dependent && output.qualifier.as_deref() == Some(qualifier))
    }

    pub(in crate::statements::predicates) fn row_dependent_bare(&self, column: &str) -> bool {
        sole_output(self, column).is_some_and(|output| output.row_dependent)
    }
}

struct FromOutput {
    owner: OutputOwner,
    columns: Vec<String>,
    qualifier: Option<String>,
    row_dependent: bool,
}

enum OutputOwner {
    Instance(usize),
    NonBase,
}

pub(in crate::statements::predicates) enum BareBinding {
    Current,
    Other,
    Unknown,
}

pub(in crate::statements::predicates) fn bare_binding(
    outputs: &FromOutputs,
    column: &str,
    index: usize,
) -> BareBinding {
    let Some(output) = sole_output(outputs, column) else {
        return BareBinding::Unknown;
    };
    match &output.owner {
        OutputOwner::NonBase => BareBinding::Other,
        OutputOwner::Instance(owner) if *owner == index => BareBinding::Current,
        OutputOwner::Instance(_) => BareBinding::Other,
    }
}

fn sole_output<'a>(outputs: &'a FromOutputs, column: &str) -> Option<&'a FromOutput> {
    if outputs.opaque {
        return None;
    }
    let mut matches = outputs.items.iter().filter_map(|output| {
        let count = output
            .columns
            .iter()
            .filter(|candidate| candidate.as_str() == column)
            .count();
        (count > 0).then_some((output, count))
    });
    let (output, count) = matches.next()?;
    (count == 1 && matches.next().is_none()).then_some(output)
}

fn factor_columns(factor: &TableFactor) -> Option<Vec<String>> {
    if let TableFactor::Derived {
        subquery, alias, ..
    } = factor
    {
        return strict_derived_columns(subquery, alias.as_ref());
    }
    let alias = super::super::factor_alias(factor)?;
    let columns: Vec<_> = alias
        .columns
        .iter()
        .map(|column| ident_key(&column.name))
        .collect();
    (!columns.is_empty()).then_some(columns)
}

fn row_dependent(factor: &TableFactor) -> bool {
    match factor {
        TableFactor::Derived { lateral, .. } => *lateral,
        TableFactor::UNNEST { array_exprs, .. } => array_exprs.iter().any(has_row_reference),
        TableFactor::Table { args: Some(_), .. }
        | TableFactor::Function { .. }
        | TableFactor::TableFunction { .. }
        | TableFactor::XmlTable { .. }
        | TableFactor::JsonTable { .. } => true,
        _ => false,
    }
}

fn has_row_reference(expr: &Expr) -> bool {
    struct Scan {
        row_dependent: bool,
    }
    impl Visitor for Scan {
        type Break = ();
        fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
            match expr {
                Expr::Identifier(_)
                | Expr::CompoundIdentifier(_)
                | Expr::QualifiedWildcard(..)
                | Expr::Function(_)
                | Expr::Subquery(_)
                | Expr::Exists { .. }
                | Expr::In {
                    target: InTarget::Subquery(_),
                    ..
                } => {
                    self.row_dependent = true;
                    return ControlFlow::Break(());
                }
                _ => {}
            }
            ControlFlow::Continue(())
        }
    }
    let mut scan = Scan {
        row_dependent: false,
    };
    let _ = expr.visit_erased(&mut scan);
    scan.row_dependent
}
