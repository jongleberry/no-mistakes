use crate::fx::{FxHashMap, FxHashSet};
use crate::idents::{ident_key, object_name_key};
use sqlparser::ast::{
    Expr, FunctionArg, FunctionArgExpr, FunctionArguments, Query, Select, SelectItem,
    SelectItemQualifiedWildcardKind, SetExpr, TableFactor, Visit, Visitor,
};
use std::ops::ControlFlow;

#[derive(Default)]
pub struct WholeRowUses {
    all: bool,
    names: FxHashSet<String>,
}

impl WholeRowUses {
    pub fn in_select(select: &Select) -> Self {
        let mut uses = Self::default();
        let _ = uses.pre_visit_select(select);
        let _ = select.projection.visit(&mut uses);
        let _ = select.selection.visit(&mut uses);
        let _ = select.having.visit(&mut uses);
        let _ = select.group_by.visit(&mut uses);
        for table in &select.from {
            for join in &table.joins {
                let _ = join.join_operator.visit(&mut uses);
            }
        }
        uses
    }

    pub fn narrows_derived(&self, factor: &TableFactor) -> bool {
        matches!(factor, TableFactor::Derived { alias, .. }
            if !self.all && alias.as_ref().is_none_or(|alias| !self.names.contains(&ident_key(&alias.name))))
    }
}

impl Visitor for WholeRowUses {
    type Break = ();

    fn pre_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        for item in &select.projection {
            match item {
                SelectItem::Wildcard(_) => self.all = true,
                SelectItem::QualifiedWildcard(
                    SelectItemQualifiedWildcardKind::ObjectName(name),
                    _,
                ) => {
                    self.names.insert(object_name_key(name));
                }
                _ => {}
            }
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        match expr {
            Expr::Identifier(name) => {
                self.names.insert(ident_key(name));
            }
            Expr::QualifiedWildcard(name, _) => {
                self.names.insert(object_name_key(name));
            }
            Expr::Wildcard(_) => self.all = true,
            Expr::Function(func) => {
                if let FunctionArguments::List(args) = &func.args {
                    for arg in &args.args {
                        if let FunctionArgExpr::QualifiedWildcard(name) = match arg {
                            FunctionArg::Unnamed(arg)
                            | FunctionArg::Named { arg, .. }
                            | FunctionArg::ExprNamed { arg, .. } => arg,
                        } {
                            self.names.insert(object_name_key(name));
                        }
                    }
                }
            }
            _ => {}
        }
        ControlFlow::Continue(())
    }
}

#[derive(Default)]
struct Uses {
    references: usize,
    narrowed: usize,
}

struct CteUses(FxHashMap<String, Uses>);

impl Visitor for CteUses {
    type Break = ();

    fn pre_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        let direct = select.from.iter().flat_map(|table| {
            std::iter::once(&table.relation).chain(table.joins.iter().map(|join| &join.relation))
        });
        let mut whole_rows = None;
        for factor in direct {
            let Some((name, alias)) = cte_reference(factor) else {
                continue;
            };
            if let Some(uses) = self.0.get_mut(&name) {
                let whole_rows = whole_rows.get_or_insert_with(|| WholeRowUses::in_select(select));
                if !whole_rows.all && !whole_rows.names.contains(&alias) {
                    uses.narrowed += 1;
                }
            }
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        if let Some((name, _)) = cte_reference(factor) {
            if let Some(uses) = self.0.get_mut(&name) {
                uses.references += 1;
            }
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        self.count_table_arms(&query.body);
        ControlFlow::Continue(())
    }
}

impl CteUses {
    fn count_table_arms(&mut self, expr: &SetExpr) {
        match expr {
            SetExpr::Table(table) if table.schema_name.is_none() => {
                if let Some(uses) = table
                    .table_name
                    .as_ref()
                    .and_then(|name| self.0.get_mut(&ident_key(name)))
                {
                    uses.references += 1;
                }
            }
            SetExpr::SetOperation { left, right, .. } => {
                self.count_table_arms(left);
                self.count_table_arms(right);
            }
            _ => {}
        }
    }
}

fn cte_reference(factor: &TableFactor) -> Option<(String, String)> {
    let TableFactor::Table {
        name,
        alias,
        args: None,
        ..
    } = factor
    else {
        return None;
    };
    if name.0.len() != 1 {
        return None;
    }
    let name = object_name_key(name);
    let alias = alias
        .as_ref()
        .map_or_else(|| name.clone(), |alias| ident_key(&alias.name));
    Some((name, alias))
}

pub fn narrowed_ctes(query: &Query) -> FxHashSet<String> {
    let Some(with) = query.with.as_ref().filter(|with| !with.recursive) else {
        return FxHashSet::default();
    };
    let mut uses = CteUses(
        with.cte_tables
            .iter()
            .map(|cte| (ident_key(&cte.alias.name), Uses::default()))
            .collect(),
    );
    let _ = query.visit(&mut uses);
    uses.0
        .into_iter()
        .filter_map(|(name, uses)| {
            (uses.references > 0 && uses.references == uses.narrowed).then_some(name)
        })
        .collect()
}

pub fn visible_items(select: &Select, narrowed: bool) -> impl Iterator<Item = &SelectItem> {
    select.projection.iter().filter(move |item| {
        !narrowed
            || !matches!(
                item,
                SelectItem::Wildcard(_) | SelectItem::QualifiedWildcard(..)
            )
    })
}
