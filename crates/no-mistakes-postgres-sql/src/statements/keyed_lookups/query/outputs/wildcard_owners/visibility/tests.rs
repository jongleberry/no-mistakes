use super::WildcardOwners;
use crate::erased_visit::VisitErased;
use sqlparser::ast::{Expr, Query, Select, TableFactor, Visitor};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;
use std::ops::ControlFlow;

#[derive(Default)]
struct Probe {
    owners: WildcardOwners,
    seen: Vec<[bool; 3]>,
    ancestor_scopes: Vec<Option<usize>>,
}

impl Visitor for Probe {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        self.owners.enter_query(query);
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.owners.leave_query();
        ControlFlow::Continue(())
    }

    fn pre_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        self.owners.enter_select(select);
        ControlFlow::Continue(())
    }

    fn post_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        self.owners.leave_select(select);
        ControlFlow::Continue(())
    }

    fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        super::enter_factor(&mut self.owners, factor);
        ControlFlow::Continue(())
    }

    fn post_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        super::leave_factor(&mut self.owners, factor);
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        self.owners.enter_expression(expr);
        if matches!(expr, Expr::Function(function) if function.name.to_string() == "pg_catalog.to_jsonb")
        {
            self.seen
                .push(["earlier", "later", "ancestor"].map(|name| self.owners.contains(name)));
            self.ancestor_scopes.push(
                self.owners
                    .local
                    .iter()
                    .rposition(|scope| scope.inputs.qualifiers.contains("ancestor")),
            );
        }
        ControlFlow::Continue(())
    }

    fn post_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        self.owners.leave_expression(expr);
        ControlFlow::Continue(())
    }
}

#[test]
fn derived_inputs_see_their_lexical_from_scope() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/review-aggregate-demand/lateral-visibility.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let mut visited = Probe::default();
    assert!(statements.visit_erased(&mut visited).is_continue());
    assert_eq!(
        visited.seen,
        [
            [true, true, true],
            [true, false, true],
            [true, true, true],
            [false, false, true],
            [true, false, true],
        ]
    );
}

#[test]
fn join_predicates_and_xml_arguments_exclude_later_inputs() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/review-aggregate-followups/wildcard-visibility.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let mut visited = Probe::default();
    assert!(statements.visit(&mut visited).is_continue());
    assert_eq!(
        visited.seen,
        [
            [true, false, true],
            [true, false, true],
            [true, false, true],
            [true, true, true]
        ]
    );
    assert_eq!(
        visited.ancestor_scopes,
        [Some(0), Some(0), Some(0), Some(1)]
    );
}
