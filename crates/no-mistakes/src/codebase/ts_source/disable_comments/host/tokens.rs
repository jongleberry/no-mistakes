use super::Region;

pub(super) fn python(source: &str) -> Option<Vec<Region>> {
    use ruff_python_ast::token::TokenKind;
    use ruff_text_size::Ranged;
    use ruff_python_parser::{parse_unchecked, Mode, ParseOptions};
    let parsed = parse_unchecked(source, ParseOptions::from(Mode::Module));
    if !parsed.has_valid_syntax() {
        return None;
    }
    Some(
        parsed
            .tokens()
            .iter()
            .filter(|token| token.kind() == TokenKind::Comment)
            .map(|token| Region::Comment(token.range().into()))
            .collect(),
    )
}

pub(super) fn toml(source: &str) -> Vec<Region> {
    use toml_parser::{lexer::TokenKind, Source};
    Source::new(source)
        .lex()
        .filter(|token| token.kind() == TokenKind::Comment)
        .map(|token| Region::Comment(token.span().start()..token.span().end()))
        .collect()
}
