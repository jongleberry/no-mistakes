use super::{collect, Expression};
use oxc_ast::ast::Statement;
use std::path::Path;

#[test]
fn standalone_tag_fingerprints_keep_sql_content_across_reflow() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-baseline/fingerprints/direct-tags.ts");
    let source = std::fs::read_to_string(&fixture).unwrap();
    let digests = crate::ast::with_program(&fixture, &source, |program, _| {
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
                Some(collect(program, &[span].into()).sql_parts[&part].clone())
            })
            .collect::<Vec<_>>()
    })
    .unwrap();
    assert_eq!(digests.len(), 3);
    assert_eq!(digests[0], digests[1]);
    assert_ne!(digests[0], digests[2]);
}
