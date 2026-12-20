use super::JoinScan;
use crate::ast::parse;
use crate::extract::extract_held_client_tests::extract_held_client;
use crate::extract::ImportCollector;
use oxc_allocator::Allocator;
use oxc_ast::ast::{Declaration, Statement};
use oxc_span::SourceType;
use std::cell::Cell;
use std::path::Path;

#[test]
fn scans_branches_once_per_producer() {
    let source = include_str!(
        "../../../../../test-cases/rules/postgres-held-client-imported-calls/fixture/branch-work/src/example.ts"
    );
    let allocator = Allocator::default();
    let parsed = parse(
        Path::new("example.ts"),
        &allocator,
        source,
        SourceType::ts(),
    );
    let mut collector = ImportCollector::default();
    let mut facts = extract_held_client(source);
    // Replay the same function bodies without entering a callable scope.
    for checkout in &mut facts.checkouts {
        checkout.owner = None;
    }
    collector.value_flow.held_client.checkouts = facts.checkouts;
    let visits = Cell::new(0);
    for stmt in &parsed.program.body {
        let Statement::ExportDeclaration(export) = stmt else {
            continue;
        };
        if let Declaration::FunctionDeclaration(function) = &export.declaration {
            let body = function.body.as_ref().unwrap();
            JoinScan::run(&mut collector, &body.statements, || {
                visits.set(visits.get() + 1);
            });
        }
    }
    // Only detached has an if/else. Its four later awaits must not
    // multiply branch selection work for the two saved task calls.
    assert_eq!(visits.get(), 2);
}
