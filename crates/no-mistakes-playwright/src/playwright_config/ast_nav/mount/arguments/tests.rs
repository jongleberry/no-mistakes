use super::super::{mount_bindings, Evidence, Expression};
use crate::playwright_config::writes::exclude_config_writes;
use crate::test_support::fixture_path;

#[test]
fn argument_capture_preserves_caller_references_across_expression_forms() {
    let path = fixture_path(&[
        "codebase-analysis",
        "playwright-argument-capture",
        "arguments.ts",
    ]);
    let source = std::fs::read_to_string(&path).unwrap();
    crate::ast::with_program(&path, &source, |program, _| {
        let mut caller = mount_bindings(program);
        let written = exclude_config_writes(program, &mut caller);
        let Expression::ArrowFunctionExpression(pick) = caller["pick"] else {
            panic!("expected a config factory");
        };
        for (name, count) in [
            ("nullish", 1),
            ("logical", 1),
            ("template", 1),
            ("sequence", 1),
            ("parenthesized", 1),
            ("cast", 1),
            ("spread", 1),
            ("closure", 1),
            ("parameter", 0),
            ("local", 0),
            ("sibling", 1),
        ] {
            let mut bindings = caller.clone();
            super::capture(caller[name], &pick.params, &caller, &mut bindings, &written);
            let captures = bindings.iter().filter(|(key, _)| key.starts_with(':'));
            assert_eq!(captures.clone().count(), count, "{name}");
            for (_, source) in captures {
                assert!(std::ptr::eq(*source, caller["config"]), "{name}");
            }
            if matches!(name, "nullish" | "logical") {
                bindings.insert("config".to_owned(), caller[name]);
                let evidence = Evidence::new(program, &bindings, &written);
                assert!(
                    evidence
                        .result(pick.body.as_expression().unwrap())
                        .is_some(),
                    "{name}"
                );
            }
        }
    })
    .unwrap();
}
