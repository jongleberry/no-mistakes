use pulldown_cmark::{Event, HeadingLevel, Parser, Tag, TagEnd};

fn default_include_patterns() -> Vec<String> {
    let source = super::read(
        &super::repo_root().join("crates/no-mistakes/src/codebase/rules/no_raw_ephemeral_port.rs"),
    );
    let file = syn::parse_file(&source).expect("no_raw_ephemeral_port.rs must parse");
    let item = file
        .items
        .iter()
        .find_map(|item| match item {
            syn::Item::Const(item) if item.ident == "DEFAULT_INCLUDE" => Some(item),
            _ => None,
        })
        .expect("no-raw-ephemeral-port must define DEFAULT_INCLUDE");
    let expr = match item.expr.as_ref() {
        syn::Expr::Reference(reference) => reference.expr.as_ref(),
        expr => expr,
    };
    let syn::Expr::Array(array) = expr else {
        panic!("DEFAULT_INCLUDE must be an array literal")
    };
    array
        .elems
        .iter()
        .map(|expr| match expr {
            syn::Expr::Lit(expr) => match &expr.lit {
                syn::Lit::Str(pattern) => pattern.value(),
                _ => panic!("DEFAULT_INCLUDE entries must be strings"),
            },
            _ => panic!("DEFAULT_INCLUDE entries must be literals"),
        })
        .collect()
}

fn documented_include_patterns(body: &str) -> Vec<String> {
    let mut heading_level = None;
    let mut heading = String::new();
    let mut in_section = false;
    let mut in_item = false;
    let mut patterns = Vec::new();
    for event in Parser::new(body) {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                heading_level = Some(level);
                heading.clear();
                in_section = false;
            }
            Event::Text(text) | Event::Code(text) if heading_level.is_some() => {
                heading.push_str(&text);
            }
            Event::End(TagEnd::Heading(_)) => {
                in_section =
                    heading_level == Some(HeadingLevel::H2) && heading == "Default include";
                heading_level = None;
            }
            Event::Start(Tag::Item) if in_section => in_item = true,
            Event::End(TagEnd::Item) => in_item = false,
            Event::Code(pattern) if in_section && in_item => patterns.push(pattern.to_string()),
            _ => {}
        }
    }
    patterns
}

#[test]
fn no_raw_ephemeral_port_default_include_docs_match_the_rule() {
    let expected = default_include_patterns();
    assert!(
        !expected.is_empty(),
        "DEFAULT_INCLUDE extraction must find the rule's patterns"
    );
    let root = super::repo_root();
    for path in [
        "docs/rules/no-raw-ephemeral-port.md",
        "plugins/no-mistakes/skills/no-mistakes/references/rules/no-raw-ephemeral-port.md",
    ] {
        let body = super::read(&root.join(path));
        assert_eq!(
            documented_include_patterns(&body),
            expected,
            "{path} must list DEFAULT_INCLUDE exactly"
        );
    }
}

#[test]
fn no_raw_ephemeral_port_documents_the_oauth_loopback_allow_exception() {
    let root = super::repo_root();
    let reference =
        super::read(&root.join(
            "plugins/no-mistakes/skills/no-mistakes/references/rules/no-raw-ephemeral-port.md",
        ));
    for needle in [
        "src/oauth-loopback-listener.ts",
        "RFC 8252",
        "server.listen(0, \"127.0.0.1\")",
    ] {
        assert!(
            reference.contains(needle),
            "skill reference missing {needle}"
        );
    }
    let docs = super::read(&root.join("docs/rules/no-raw-ephemeral-port.md"));
    assert!(docs.contains("RFC 8252"));
    assert!(docs.contains("skill reference"));
}
