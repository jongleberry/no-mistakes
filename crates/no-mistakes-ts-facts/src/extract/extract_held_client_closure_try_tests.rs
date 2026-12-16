use super::super::super::extract_held_client_tests::extract_held_client;
use super::super::super::ImportCollector;
use super::{walk_statement, Exit, Guard, PathState};

#[test]
fn finalizer_writes_on_breaking_paths_are_not_return_only() {
    let source = r#"
async function finalizerLeak(pool, items, other, url) {
  const cLeak = await pool.connect();
  async function finish() {
    for (const item of items) {
      if (item) {
        if (item.skip) {
          try {
            break;
          } finally {
            cLeak = other;
          }
        }
        return;
      }
    }
    cLeak.release();
    await fetch(url);
  }
  await finish();
}
async function finalizerControl(pool, items, other, url) {
  const cControl = await pool.connect();
  async function finish() {
    for (const item of items) {
      if (item) {
        if (item.skip) {
          try {
            break;
          } finally {
            noop();
          }
        }
        cControl = other;
        return;
      }
    }
    cControl.release();
    await fetch(url);
  }
  await finish();
}
"#;
    let facts = extract_held_client(source);
    let covers = |name, marker| {
        let write = source.find(marker).unwrap() as u32;
        facts
            .closure_guards
            .iter()
            .find(|guard| guard.name == name)
            .is_some_and(|guard| {
                guard
                    .exited_regions
                    .iter()
                    .any(|&(start, end)| start <= write && write < end)
            })
    };
    assert!(
        !covers("cLeak", "cLeak = other"),
        "{:?}",
        facts.closure_guards
    );
    assert!(
        covers("cControl", "cControl = other"),
        "{:?}",
        facts.closure_guards
    );
}

#[test]
fn finalizer_extends_breaking_pending_exits() {
    use crate::ast::parse;
    use oxc_allocator::Allocator;
    use oxc_span::SourceType;
    use std::path::Path;

    let source = "try { break; } finally { client = other; }";
    let allocator = Allocator::default();
    let parsed = parse(Path::new("sample.ts"), &allocator, source, SourceType::ts());
    let oxc_ast::ast::Statement::TryStatement(try_stmt) = &parsed.program.body[0] else {
        panic!("expected a try statement");
    };
    let collector = ImportCollector::default();
    let guard = Guard {
        name: "client",
        collector: &collector,
        locals: Vec::new(),
        blocked: Vec::new(),
        nonthrowing: None,
        in_try: false,
    };
    let mut state = PathState::default();
    walk_statement(try_stmt, &guard, &mut state);
    let finalizer_end = try_stmt.finalizer.as_ref().unwrap().span.end;
    let breaking = state
        .pending
        .iter()
        .find(|exit| matches!(exit.kind, Exit::Break(None)))
        .expect("the breaking exit remains pending");
    assert_eq!(breaking.end, finalizer_end);
}
