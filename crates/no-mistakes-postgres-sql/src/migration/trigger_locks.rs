use crate::erased_visit::VisitErased;
use sqlparser::ast::{Query, Spanned, Statement, Visitor};
use std::ops::ControlFlow;

pub(crate) fn body_facts(
    sql: &str,
    procedural: bool,
    trigger: bool,
    declarations: bool,
) -> crate::types::SqlSchemaFileFacts {
    let located = if procedural {
        crate::parse::parse_postgres_body_with_function_sources(sql)
    } else {
        crate::parse::parse_postgres_sql_with_function_sources(sql)
    };
    let mut locks = Locks(Vec::new());
    if trigger {
        let mut executed = Vec::new();
        for statement in &located {
            if !matches!(statement.statement, Statement::Prepare { .. }) {
                crate::statements::walk_executed(&statement.statement, &mut executed);
            }
        }
        for statement in executed {
            if !matches!(statement, Statement::CreateView(view) if !view.materialized) {
                let _ = statement.visit_erased(&mut locks);
            }
        }
        if procedural {
            locks.0.extend(value_lines(sql, declarations));
        }
    }
    let mut facts =
        super::recovery::extract_located_migration_facts(sql, located, procedural, trigger);
    facts.trigger_row_lock_lines.extend(locks.0);
    facts
}

pub(super) fn value_lines(sql: &str, declarations: bool) -> Vec<usize> {
    let mut locks = Locks(Vec::new());
    for value in crate::parse::procedural_values(sql, declarations) {
        let _ = value.visit_erased(&mut locks);
    }
    locks.0
}

struct Locks(Vec<usize>);

impl Visitor for Locks {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        if !query.locks.is_empty() {
            self.0.push(query.span().start.line.max(1) as usize);
        }
        ControlFlow::Continue(())
    }
}
