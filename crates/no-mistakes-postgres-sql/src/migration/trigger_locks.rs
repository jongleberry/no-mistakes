use crate::erased_visit::VisitErased;
use sqlparser::ast::{Query, Spanned, Visitor};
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
        for statement in &located {
            let _ = statement.statement.visit_erased(&mut locks);
        }
        if procedural {
            for value in crate::parse::procedural_values(sql, declarations) {
                let _ = value.visit_erased(&mut locks);
            }
        }
    }
    let mut facts = super::recovery::extract_located_migration_facts(sql, located, procedural);
    locks.0.sort_unstable();
    locks.0.dedup();
    facts.trigger_row_lock_lines.extend(locks.0);
    facts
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
