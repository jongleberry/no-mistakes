use sqlparser::dialect::Dialect;

#[derive(Debug)]
pub(super) struct RawPostgresDialect;

impl Dialect for RawPostgresDialect {
    fn is_delimited_identifier_start(&self, character: char) -> bool {
        character == '"'
    }
    fn is_identifier_start(&self, character: char) -> bool {
        character.is_alphabetic() || character == '_' || !character.is_ascii()
    }
    fn is_identifier_part(&self, character: char) -> bool {
        character.is_alphanumeric() || matches!(character, '$' | '_') || !character.is_ascii()
    }
    fn supports_nested_comments(&self) -> bool {
        true
    }
    fn supports_string_escape_constant(&self) -> bool {
        true
    }
}
