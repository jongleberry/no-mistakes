use super::{executor_bindings, first_call_argument, is_database_call, MEMBER_QUERY_OPT_IN};
use crate::embedded::EmbeddedSqlOptions;
use oxc_allocator::Allocator;
use oxc_ast::ast::Expression;
use oxc_span::SourceType;
use std::collections::HashSet;
use std::path::Path;

#[test]
fn is_database_call_and_bindings_from_program() {
    let allocator = Allocator::default();
    let source = "import { query } from '@example/db'\nquery('SELECT 1')\nquery(...sql)\nclient.query('SELECT 2')\nfoo.bar('no')\n";
    let parsed =
        no_mistakes_ts_facts::ast::parse(Path::new("db.ts"), &allocator, source, SourceType::ts());
    let bindings = executor_bindings(
        &parsed.program,
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    );
    assert!(bindings.contains("query"));
    assert!(!bindings.contains(MEMBER_QUERY_OPT_IN));
    let empty = HashSet::new();
    let mut saw_member = false;
    let mut direct_args = Vec::new();
    for statement in &parsed.program.body {
        if let oxc_ast::ast::Statement::ExpressionStatement(expr) = statement {
            if let Expression::CallExpression(call) = &expr.expression {
                if call.callee.is_member_expression() && is_database_call(call, &bindings) {
                    saw_member = true;
                    assert!(!is_database_call(call, &empty));
                } else if is_database_call(call, &bindings) {
                    direct_args.push(first_call_argument(call).is_some());
                }
            }
        }
    }
    assert!(!saw_member);
    assert_eq!(direct_args, [true, false]);
}
