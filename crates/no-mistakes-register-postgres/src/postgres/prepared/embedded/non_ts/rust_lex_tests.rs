use super::lex;

#[test]
fn comment_spans_ignore_comment_text_inside_strings() {
    let source = "let a = \"// not\"; // real\n/* block */ x;";
    let lexed = lex(source);
    let texts: Vec<_> = lexed
        .comment_spans
        .iter()
        .map(|&(start, end)| &source[start as usize..end as usize])
        .collect();
    assert_eq!(texts, ["// real", "/* block */"]);
    assert_eq!(lexed.semicolons.len(), 2);
}
