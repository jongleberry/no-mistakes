//! Defer Unicode literal decoding until its optional UESCAPE is in the same inventory.
use sqlparser::{
    dialect::{Dialect, PostgreSqlDialect},
    tokenizer::{Token, TokenWithSpan},
};

#[derive(Debug)]
pub(super) struct SourceDialect;
impl Dialect for SourceDialect {
    fn dialect(&self) -> std::any::TypeId {
        std::any::TypeId::of::<PostgreSqlDialect>()
    }
    fn is_identifier_start(&self, ch: char) -> bool {
        PostgreSqlDialect {}.is_identifier_start(ch)
    }
    fn is_identifier_part(&self, ch: char) -> bool {
        PostgreSqlDialect {}.is_identifier_part(ch)
    }
    fn is_delimited_identifier_start(&self, ch: char) -> bool {
        PostgreSqlDialect {}.is_delimited_identifier_start(ch)
    }
    fn is_custom_operator_part(&self, ch: char) -> bool {
        PostgreSqlDialect {}.is_custom_operator_part(ch)
    }
    fn supports_nested_comments(&self) -> bool {
        true
    }
    fn supports_string_escape_constant(&self) -> bool {
        true
    }
    fn supports_numeric_literal_underscores(&self) -> bool {
        true
    }
    fn supports_geometric_types(&self) -> bool {
        true
    }
    fn supports_tilde_like_match_operator(&self) -> bool {
        true
    }
    fn supports_non_decimal_integer_literals(&self) -> bool {
        true
    }
}

pub(super) fn prepare(tokens: &mut Vec<TokenWithSpan>) {
    let mut output = Vec::with_capacity(tokens.len());
    let mut index = 0;
    while index < tokens.len() {
        let parts = &tokens[index..];
        let literal = match parts {
            [prefix, ampersand, literal, ..]
                if matches!(&prefix.token, Token::Word(word) if word.quote_style.is_none() && word.value.eq_ignore_ascii_case("u"))
                    && ampersand.token == Token::Ampersand
                    && prefix.span.end == ampersand.span.start
                    && ampersand.span.end == literal.span.start =>
            {
                if let Token::SingleQuotedString(value) = &literal.token {
                    Some((prefix, literal, value))
                } else {
                    None
                }
            }
            _ => None,
        };
        if let Some((prefix, literal, value)) = literal {
            let mut content = value.replace('\'', "''");
            let mut end = literal.span.end;
            let mut next = index + 3;
            for (at, fragment) in super::unicode_decode::continuations(tokens, next) {
                content.push_str(&fragment.replace('\'', "''"));
                end = tokens[at].span.end;
                next = at + 1;
            }
            let (clause, clause_end) =
                super::unicode_decode::escape_after_with_end(tokens, next, false);
            let decoded = match clause {
                super::unicode_decode::EscapeClause::Absent => {
                    super::unicode::decode_unicode_string(&content, '\\')
                }
                super::unicode_decode::EscapeClause::Valid(escape) => {
                    end = tokens[clause_end - 1].span.end;
                    next = clause_end;
                    super::unicode::decode_unicode_string(&content, escape)
                }
                super::unicode_decode::EscapeClause::Malformed => None,
            };
            let token = match decoded {
                Some(value) if !value.contains('\0') => Token::UnicodeStringLiteral(value),
                // Preserve a located invalid token so recovery can keep neighbors.
                _ => Token::Char('\0'),
            };
            output.push(TokenWithSpan {
                token,
                span: sqlparser::tokenizer::Span {
                    start: prefix.span.start,
                    end,
                },
            });
            index = next;
        } else {
            output.push(tokens[index].clone());
            index += 1;
        }
    }
    *tokens = output;
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
