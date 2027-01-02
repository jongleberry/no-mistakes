use super::{extract, JestDocblock};

fn environment(source: &str) -> Option<(String, u32)> {
    extract(source).and_then(|docblock| docblock.environment)
}

#[test]
fn extracts_leading_docblock() {
    let source = "/** @jest-environment jsdom */\nrequire(\"kit/tools\");\n";
    assert_eq!(environment(source), Some(("jsdom".to_owned(), 1)));
}

#[test]
fn extracts_options_json() {
    let source = "/**\n * @jest-environment-options {\"customExportConditions\": [\"browser\"]}\n */\nrequire(\"x\");\n";
    let extracted = extract(source).expect("docblock");
    assert_eq!(
        extracted.environment_options,
        Some(("{\"customExportConditions\": [\"browser\"]}".to_owned(), 2))
    );
}

#[test]
fn ignores_line_comments() {
    let source = "// @jest-environment jsdom\nrequire(\"kit/tools\");\n";
    assert!(extract(source).is_none());
}

#[test]
fn ignores_a_docblock_after_a_license_comment() {
    let source = "/* license */\n/** @jest-environment jsdom */\nrequire(\"x\");\n";
    assert!(extract(source).is_none());
}

#[test]
fn ignores_a_docblock_after_a_shebang() {
    let source = "#!/usr/bin/env node\n/** @jest-environment jsdom */\nrequire(\"x\");\n";
    assert!(extract(source).is_none());
}

#[test]
fn ignores_a_docblock_after_code() {
    let source = "require(\"x\");\n/** @jest-environment jsdom */\n";
    assert!(extract(source).is_none());
}

#[test]
fn skips_whitespace_before_the_docblock() {
    let source = "\n\n  \t\n/** @jest-environment jsdom */\nrequire(\"x\");\n";
    assert_eq!(environment(source), Some(("jsdom".to_owned(), 4)));
}

#[test]
fn ignores_a_pragma_inside_prose() {
    let source = "/** use @jest-environment jsdom for dom tests */\nrequire(\"x\");\n";
    assert!(extract(source).is_none());
}

#[test]
fn joins_a_continued_options_value() {
    let source = "/**\n * @jest-environment-options {\"customExportConditions\":\n *   [\"browser\"]}\n */\nrequire(\"x\");\n";
    let extracted = extract(source).expect("docblock");
    assert_eq!(
        extracted.environment_options,
        Some(("{\"customExportConditions\": [\"browser\"]}".to_owned(), 2))
    );
}

#[test]
fn does_not_join_a_continuation_running_into_the_comment_end() {
    let source = "/**\n * @jest-environment-options {\"a\":\n * 1}*/\nrequire(\"x\");\n";
    let extracted = extract(source).expect("docblock");
    assert_eq!(
        extracted.environment_options,
        Some(("{\"a\":".to_owned(), 2))
    );
}

#[test]
fn strips_a_trailing_line_comment_from_a_value() {
    let source = "/** @jest-environment jsdom // use the dom\n */\nrequire(\"x\");\n";
    assert_eq!(environment(source), Some(("jsdom".to_owned(), 1)));
}

#[test]
fn repeated_environment_is_invalid() {
    let source =
        "/**\n * @jest-environment node\n * @jest-environment jsdom\n */\nrequire(\"x\");\n";
    let extracted = extract(source).expect("docblock");
    assert!(extracted.environment_repeated);
    assert_eq!(extracted.environment, Some(("node".to_owned(), 2)));
}

#[test]
fn repeated_environment_options_is_invalid() {
    let source = "/**\n * @jest-environment-options {\"a\": 1}\n * @jest-environment-options {\"b\": 2}\n */\nrequire(\"x\");\n";
    let extracted = extract(source).expect("docblock");
    assert!(extracted.environment_options_repeated);
}

#[test]
fn handles_crlf_line_endings() {
    let source = "/**\r\n * @jest-environment jsdom\r\n */\r\nrequire(\"x\");\r\n";
    assert_eq!(environment(source), Some(("jsdom".to_owned(), 2)));
}

#[test]
fn reads_a_single_star_block_comment() {
    let source = "/*\n @jest-environment jsdom\n */\nrequire(\"x\");\n";
    assert_eq!(environment(source), Some(("jsdom".to_owned(), 2)));
}

#[test]
fn does_not_join_a_continuation_holding_a_line_comment() {
    let source =
        "/**\n * @jest-environment-options {\"a\":\n * 1 // one\n * }\n */\nrequire(\"x\");\n";
    let extracted = extract(source).expect("docblock");
    assert_eq!(
        extracted.environment_options,
        Some(("{\"a\":".to_owned(), 2))
    );
}

#[test]
fn empty_docblock_is_none() {
    assert!(extract("/** nothing here */\nx();").is_none());
    assert!(JestDocblock::default().is_empty());
}
