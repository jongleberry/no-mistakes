/// Base64url (unpadded, matching Node's `Buffer.toString("base64url")`) of
/// the UTF-8 bytes of `value` — used to turn arbitrary workflow/job/remote
/// target strings into valid Mermaid node identifiers. Hand-rolled rather
/// than pulling in a `base64` dependency for one call site.
pub(super) fn hash_id(value: &str) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let bytes = value.as_bytes();
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
        let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(ALPHABET[((n >> 18) & 0x3F) as usize] as char);
        out.push(ALPHABET[((n >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(ALPHABET[((n >> 6) & 0x3F) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(ALPHABET[(n & 0x3F) as usize] as char);
        }
    }
    out
}

/// Order matters: `&` must be escaped first, or the entities this inserts
/// (`&amp;`, `&#35;`, ...) would themselves get re-escaped.
pub(super) fn escape_label(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('#', "&#35;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
