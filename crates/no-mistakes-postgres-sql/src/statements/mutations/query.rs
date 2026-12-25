use super::Collector;
use sqlparser::ast::{Query, SetExpr};

impl<'ast> Collector<'_, '_, '_, 'ast> {
    pub(super) fn collect_query(&mut self, query: &'ast Query, outer: &[String]) {
        let mut ctes = outer.to_vec();
        let visible = self.with_items.len();
        if let Some(with) = &query.with {
            for cte in &with.cte_tables {
                let name = crate::idents::ident_key(&cte.alias.name);
                if with.recursive {
                    ctes.push(name.clone());
                    self.with_items.push(cte);
                }
                self.collect_query(&cte.query, &ctes);
                if !with.recursive {
                    ctes.push(name);
                    self.with_items.push(cte);
                }
            }
        }
        self.collect_set(&query.body, &ctes);
        self.with_items.truncate(visible);
    }

    fn collect_set(&mut self, set: &'ast SetExpr, ctes: &[String]) {
        match set {
            SetExpr::Update(statement)
            | SetExpr::Delete(statement)
            | SetExpr::Insert(statement)
            | SetExpr::Merge(statement) => self.collect_in_scope(statement, ctes),
            SetExpr::Query(query) => self.collect_query(query, ctes),
            SetExpr::SetOperation { left, right, .. } => {
                self.collect_set(left, ctes);
                self.collect_set(right, ctes);
            }
            _ => {}
        }
    }
}
