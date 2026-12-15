use super::super::ast_nav::top_level_object_bindings;
use super::{filter_writes_in_file, ImportContext, Mutation};
use crate::test_support::{fixture_path, CountingSourceAccess};

#[test]
fn filter_writes_in_file_reports_mutation_for_predeclared_loop_write() {
    let root = fixture_path(&["codebase-analysis", "playwright-readonly-validators"]);
    let sources = CountingSourceAccess::default();
    let path = root.join("predeclared-loop-mutation.config.mts");
    let source = std::fs::read_to_string(&path).unwrap();
    let invalidated = crate::ast::with_program(&path, &source, |program, _| {
        let mut bindings = top_level_object_bindings(program);
        let filter = filter_writes_in_file(
            program,
            &mut bindings,
            false,
            Some(ImportContext {
                path: &path,
                sources: Some(&sources),
            }),
        );
        assert!(!bindings.contains_key("projects"));
        filter.invalidated
    })
    .unwrap();
    assert_eq!(invalidated.get("projects"), Some(&Mutation::Call));
}
