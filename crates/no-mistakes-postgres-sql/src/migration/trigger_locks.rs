use crate::erased_visit::VisitErased;
use sqlparser::ast::{Query, Spanned, Statement, Visitor};
use std::ops::ControlFlow;

#[derive(Clone, Copy, Default)]
pub(crate) struct TriggerSource<'a> {
    pub(super) enabled: bool,
    pub(super) mapped_line: Option<&'a dyn Fn(usize) -> usize>,
}

impl TriggerSource<'_> {
    pub(super) fn line_at(self, origin: super::dynamic::Origin) -> usize {
        self.mapped_line
            .map_or(origin.line, |line_at| line_at(origin.offset))
    }
}

pub(crate) fn body_facts(
    sql: &str,
    procedural: bool,
    trigger: TriggerSource<'_>,
    declarations: bool,
) -> crate::types::SqlSchemaFileFacts {
    let located = if procedural {
        crate::parse::parse_postgres_body_with_function_sources(sql)
    } else {
        crate::parse::parse_postgres_sql_with_function_sources(sql)
    };
    let mut locks = Locks {
        lines: Vec::new(),
        sql,
        source: trigger,
    };
    if trigger.enabled {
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
            locks.lines.extend(value_lines(sql, declarations, trigger));
        }
    }
    let mut facts =
        super::recovery::extract_located_migration_facts(sql, located, procedural, trigger);
    facts.trigger_row_lock_lines.extend(locks.lines);
    facts
}

pub(super) fn value_lines(sql: &str, declarations: bool, source: TriggerSource<'_>) -> Vec<usize> {
    let mut locks = Locks {
        lines: Vec::new(),
        sql,
        source,
    };
    for value in crate::parse::procedural_values(sql, declarations) {
        let _ = value.visit_erased(&mut locks);
    }
    locks.lines
}

struct Locks<'a> {
    lines: Vec<usize>,
    sql: &'a str,
    source: TriggerSource<'a>,
}

impl Visitor for Locks<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        if !query.locks.is_empty() {
            let start = query.span().start;
            let line = self
                .source
                .mapped_line
                .map_or(start.line.max(1) as usize, |line_at| {
                    let offset =
                        super::dynamic::location_offset(self.sql, start.line, start.column)
                            .unwrap_or_default();
                    line_at(offset)
                });
            self.lines.push(line);
        }
        ControlFlow::Continue(())
    }
}
