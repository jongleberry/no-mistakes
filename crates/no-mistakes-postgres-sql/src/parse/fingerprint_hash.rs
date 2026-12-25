use super::fingerprint_text::{canonical, from_source};
use sqlparser::tokenizer::TokenWithSpan;

/// Compute a deterministic 12-hex-character hash of length-prefixed normalized parts.
pub fn short_hash(parts: impl IntoIterator<Item = impl AsRef<str>>) -> String {
    const OFFSET: u128 = 0x6c62272e07bb014262b821756295c58d;
    const PRIME: u128 = 0x0000000001000000000000000000013b;
    let mut hash = OFFSET;
    for part in parts {
        let bytes = part.as_ref().as_bytes();
        for byte in (bytes.len() as u64)
            .to_le_bytes()
            .into_iter()
            .chain(bytes.iter().copied())
        {
            hash = (hash ^ u128::from(byte)).wrapping_mul(PRIME);
        }
    }
    format!("{hash:032x}")[..12].to_owned()
}

/// Hash a statement's canonical token stream, falling back to lexing `fallback_sql`.
pub fn hash_tokens(tokens: &[TokenWithSpan], fallback_sql: &str) -> String {
    let mut parts = canonical(tokens, true).peekable();
    if parts.peek().is_some() {
        short_hash(parts)
    } else {
        short_hash(from_source(fallback_sql, true))
    }
}
