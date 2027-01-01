use super::{collect, Expression};
use oxc_ast::ast::Statement;
use oxc_span::GetSpan;
use std::path::Path;

#[test]
fn standalone_tag_fingerprints_keep_sql_content_across_reflow() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-baseline/fingerprints/direct-tags.ts");
    let source = std::fs::read_to_string(&fixture).unwrap();
    let digests = no_mistakes_core::ast::with_program(&fixture, &source, |program, _| {
        program
            .body
            .iter()
            .filter_map(|statement| {
                let Statement::ExpressionStatement(statement) = statement else {
                    return None;
                };
                let Expression::TaggedTemplateExpression(tag) = &statement.expression else {
                    return None;
                };
                let span = (tag.span.start, tag.span.end);
                let part = tag.quasi.quasis[0].span.start - 1;
                Some(collect(program, &[span].into(), &Default::default()).sql_parts[&part].clone())
            })
            .collect::<Vec<_>>()
    })
    .unwrap();
    assert_eq!(digests.len(), 3);
    assert_eq!(digests[0], digests[1]);
    assert_ne!(digests[0], digests[2]);
}

#[test]
fn literals_handle_invalid_escapes_hole_marker_collisions_and_nested_spans() {
    let source = r#"
execute(`__no_mistakes_sql_hole__ ${col}`);
execute(`SELECT \u{bad} ${col}`);
execute("\uD800");
execute();
"#;
    no_mistakes_core::ast::with_program(Path::new("virtual.ts"), source, |program, _| {
        let stmt_span = |index: usize| {
            let oxc_ast::ast::Statement::ExpressionStatement(stmt) = &program.body[index] else {
                panic!("expected expression statement");
            };
            (stmt.expression.span().start, stmt.expression.span().end)
        };
        let first = stmt_span(0);
        let second = stmt_span(1);
        let third = stmt_span(2);
        let fourth = stmt_span(3);
        let nested_extra = (first.0 + 8, first.1 - 1);
        let calls = [first, second, third, fourth].into();
        let extra = [nested_extra].into();
        let values = collect(program, &calls, &extra);
        assert!(!values.sql_parts.is_empty());
        assert!(!values.text.is_empty());
    })
    .unwrap();
}
