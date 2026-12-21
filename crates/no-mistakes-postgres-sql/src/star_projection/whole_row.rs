use super::shadow::Shadows;
use super::{classify_qualified_wildcard, QualifiedWildcardTarget};
use crate::idents::{ident_key, object_name_key};
use crate::{erased_visit::VisitErased, fx::FxHashSet};
use sqlparser::ast::{
    AccessExpr, Expr, FunctionArg, FunctionArgExpr, FunctionArguments, OrderByExpr, Query, Select,
    SelectItem, TableFactor, Visitor,
};
use std::ops::ControlFlow;

mod from;

#[derive(Default)]
pub struct WholeRowUses {
    all: bool,
    bare: FxHashSet<String>,
    names: FxHashSet<String>,
    natural_operands: FxHashSet<*const TableFactor>,
    depth: usize,
    field_roots: Vec<*const Expr>,
    shadows: Shadows,
}

impl WholeRowUses {
    pub fn for_derived(select: &Select, narrowed: bool, order: &[OrderByExpr]) -> Option<Self> {
        fn has_derived(factor: &TableFactor) -> bool {
            match factor {
                TableFactor::Derived { .. } => true,
                TableFactor::NestedJoin {
                    table_with_joins, ..
                } => {
                    has_derived(&table_with_joins.relation)
                        || table_with_joins
                            .joins
                            .iter()
                            .any(|join| has_derived(&join.relation))
                }
                _ => false,
            }
        }
        select
            .from
            .iter()
            .any(|table| {
                has_derived(&table.relation)
                    || table.joins.iter().any(|join| has_derived(&join.relation))
            })
            .then(|| Self::in_select(select, narrowed, order))
    }

    pub(super) fn in_select(select: &Select, narrowed: bool, order: &[OrderByExpr]) -> Self {
        let mut uses = Self::default();
        for item in super::visible_items(select, narrowed) {
            uses.record_projection(item);
            let _ = item.visit_erased(&mut uses);
        }
        let _ = select.distinct.visit_erased(&mut uses);
        let _ = select.selection.visit_erased(&mut uses);
        let _ = select.having.visit_erased(&mut uses);
        let _ = select.group_by.visit_erased(&mut uses);
        let _ = select.named_window.visit_erased(&mut uses);
        for expression in order {
            let _ = expression.visit_erased(&mut uses);
        }
        uses.visit_from(&select.from, false);
        uses
    }

    pub fn narrows_derived(&self, factor: &TableFactor) -> bool {
        matches!(factor, TableFactor::Derived { alias, .. }
            if self.narrows(factor, alias.as_ref().map(|alias| ident_key(&alias.name)).as_deref()))
    }
    pub(super) fn narrows(&self, factor: &TableFactor, name: Option<&str>) -> bool {
        !self.all
            && !self
                .natural_operands
                .contains(&std::ptr::from_ref::<TableFactor>(factor))
            && name.is_none_or(|name| !self.names.contains(name) && !self.bare.contains(name))
    }

    // Qualified stars, nested references and NATURAL joins still demand the row.
    pub(crate) fn column_candidate(&self, factor: &TableFactor, name: &str) -> bool {
        !self.all
            && self.bare.contains(name)
            && !self.names.contains(name)
            && !self
                .natural_operands
                .contains(&std::ptr::from_ref::<TableFactor>(factor))
            && match factor {
                TableFactor::Derived { alias, .. } | TableFactor::Table { alias, .. } => {
                    alias.as_ref().is_none_or(|a| a.columns.is_empty())
                }
                _ => false,
            }
    }

    fn record_projection(&mut self, item: &SelectItem) {
        match item {
            SelectItem::Wildcard(_) if self.depth == 0 => self.all = true,
            SelectItem::QualifiedWildcard(kind, _) => match classify_qualified_wildcard(kind) {
                QualifiedWildcardTarget::ObjectName(name) => self.note(object_name_key(name)),
                QualifiedWildcardTarget::ParenthesizedIdent(ident) => {
                    self.note(ident_key(ident));
                }
                QualifiedWildcardTarget::StaticCast { .. }
                | QualifiedWildcardTarget::FixedRow(_)
                | QualifiedWildcardTarget::OtherExpr(_) => {}
            },
            _ => {}
        }
    }

    fn note(&mut self, name: String) {
        if !self.shadows.hides(&name) {
            self.names.insert(name);
        }
    }
}

impl Visitor for WholeRowUses {
    type Break = ();

    fn pre_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.depth += 1;
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.depth -= 1;
        ControlFlow::Continue(())
    }

    fn pre_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        self.shadows.enter_select(&select.from);
        for item in &select.projection {
            self.record_projection(item);
        }
        ControlFlow::Continue(())
    }

    fn post_visit_select(&mut self, _: &Select) -> ControlFlow<()> {
        self.shadows.leave_select();
        ControlFlow::Continue(())
    }

    fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        self.shadows.enter_factor(factor);
        ControlFlow::Continue(())
    }

    fn post_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        self.shadows.leave_factor(factor);
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        match expr {
            Expr::Identifier(name) => {
                if !self.field_roots.contains(&std::ptr::from_ref::<Expr>(expr)) {
                    if self.depth == 0 {
                        self.bare.insert(ident_key(name));
                    } else {
                        self.note(ident_key(name));
                    }
                }
            }
            Expr::CompoundFieldAccess { root, access_chain }
                if matches!(access_chain.first(), Some(AccessExpr::Dot(_))) =>
            {
                let mut root = root.as_ref();
                while let Expr::Nested(inner) = root {
                    root = inner;
                }
                self.field_roots.push(root);
            }
            Expr::QualifiedWildcard(name, _) => self.note(object_name_key(name)),
            Expr::Wildcard(_) if self.depth == 0 => self.all = true,
            Expr::Function(func) => {
                if let FunctionArguments::List(args) = &func.args {
                    for arg in &args.args {
                        if let FunctionArgExpr::QualifiedWildcard(name) = match arg {
                            FunctionArg::Unnamed(arg)
                            | FunctionArg::Named { arg, .. }
                            | FunctionArg::ExprNamed { arg, .. } => arg,
                        } {
                            self.note(object_name_key(name));
                        }
                    }
                }
            }
            _ => {}
        }
        ControlFlow::Continue(())
    }
}
