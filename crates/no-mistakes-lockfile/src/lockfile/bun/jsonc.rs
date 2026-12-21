use super::BunValidationError;
use serde_json::Value;

pub(in crate::lockfile) fn parse_document(content: &str) -> Result<Value, BunValidationError> {
    validate_token_boundaries(content)?;
    let options = jsonc_parser::ParseOptions {
        allow_comments: true,
        allow_loose_object_property_names: false,
        allow_trailing_commas: true,
        allow_missing_commas: false,
        allow_single_quoted_strings: false,
        allow_hexadecimal_numbers: false,
        allow_unary_plus_numbers: false,
        allow_bare_decimal_point_numbers: false,
        allow_non_finite_numbers: false,
        allow_extended_string_escapes: false,
    };
    jsonc_parser::parse_to_serde_value(content, &options).map_err(|_| BunValidationError::Malformed)
}

fn validate_token_boundaries(content: &str) -> Result<(), BunValidationError> {
    use jsonc_parser::{tokens::Token, Scanner, ScannerOptions};
    let mut scanner = Scanner::new(content, &ScannerOptions::default());
    let bytes = content.as_bytes();
    let mut end = 0;
    loop {
        let token = scanner.scan().map_err(|_| BunValidationError::Malformed)?;
        let start = scanner.token_start();
        if bytes[end..start]
            .iter()
            .any(|byte| !matches!(byte, b' ' | b'\t' | b'\n' | b'\r'))
        {
            return Err(BunValidationError::Malformed);
        }
        let Some(token) = token else {
            return Ok(());
        };
        end = scanner.token_end();
        if matches!(token, Token::String(_)) && bytes[start..end].iter().any(|byte| *byte < 0x20) {
            return Err(BunValidationError::Malformed);
        }
    }
}
