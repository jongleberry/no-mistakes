use super::super::{ast_nav::top_level_object_bindings, load::load};
use super::primitive::static_member_property;
use super::{filter_writes, Mutation};
use crate::playwright::ast;
use crate::playwright::test_support::fixture_path;
use oxc_ast::ast::{Expression, Statement};

#[test]
fn terminal_define_config_preserves_generator_primitive_read_proofs() {
    let dir = fixture_path(&["codebase-analysis", "playwright-readonly-validators"]);
    for file in [
        "primitive-define-config.ts",
        "primitive-namespace-define-config.ts",
    ] {
        let path = dir.join(file);
        let source = std::fs::read_to_string(&path).unwrap();
        let (lost, opaque) = ast::with_program(&path, &source, |program, _| {
            if file == "primitive-define-config.ts" {
                let stmt = program
                    .body
                    .iter()
                    .find_map(|stmt| match stmt {
                        Statement::ExpressionStatement(stmt) => Some(stmt),
                        _ => None,
                    })
                    .unwrap();
                assert!(static_member_property(&stmt.expression).is_none());
                let Expression::CallExpression(outer) = &stmt.expression else {
                    panic!("expected Array.from call");
                };
                let Some(Expression::CallExpression(inner)) = outer.arguments[0].as_expression()
                else {
                    panic!("expected dirs call");
                };
                let arg = inner.arguments[0].as_expression().unwrap();
                assert_eq!(
                    static_member_property(arg).map(|(_, prop)| prop).as_deref(),
                    Some("testDir")
                );
            }
            let mut bindings = top_level_object_bindings(program);
            let filter = filter_writes(program, &mut bindings, false);
            (filter.lost, filter.opaque)
        })
        .unwrap();
        assert!(lost.is_none() && !opaque, "{file}");

        let config = load(&dir, &path).expect(file);
        assert_eq!(config.projects.len(), 1, "{file}");
        assert_eq!(config.projects[0].test_dir, "browser", "{file}");
    }

    let helper = dir.join("primitive-helper.ts");
    let helper_source = std::fs::read_to_string(&helper).unwrap();
    let helper_lost = ast::with_program(&helper, &helper_source, |program, _| {
        let mut bindings = top_level_object_bindings(program);
        filter_writes(program, &mut bindings, false).lost
    })
    .unwrap();
    assert_eq!(helper_lost, Some(Mutation::Call));

    for (file, expected_snippet) in [
        ("primitive-helper.ts", "A call may mutate"),
        ("primitive-non-terminal.ts", "A call may mutate"),
        (
            "primitive-define-config-merged.ts",
            "Combine them into one config object",
        ),
        ("primitive-define-config-write.ts", "remove later writes"),
        ("primitive-define-config-alias.ts", "A call may mutate"),
        ("primitive-define-config-replaced.ts", "A call may mutate"),
        ("primitive-mutated-wrapper.ts", "A call may mutate"),
    ] {
        let error = load(&dir, &dir.join(file)).err().expect(file);
        assert!(
            error.to_string().contains(expected_snippet),
            "{file}: {error}"
        );
    }
}
