use super::{ResolutionKind, ResolvedPackage};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BunValidationError {
    Malformed,
}

pub fn parse(content: &str) -> Vec<ResolvedPackage> {
    let Ok(root) = parse_document(content) else {
        return Vec::new();
    };
    let Some(packages) = root.get("packages").and_then(|v| v.as_object()) else {
        return Vec::new();
    };
    packages
        .iter()
        .filter_map(|(name, entry)| parse_entry(name, entry))
        .collect()
}

pub(crate) fn parse_checked(content: &str) -> Result<Vec<ResolvedPackage>, BunValidationError> {
    let root = parse_document(content)?;
    let packages = root
        .get("packages")
        .and_then(|v| v.as_object())
        .ok_or(BunValidationError::Malformed)?;
    packages
        .iter()
        .map(|(name, entry)| parse_entry(name, entry).ok_or(BunValidationError::Malformed))
        .collect()
}

fn parse_entry(name: &str, entry: &serde_json::Value) -> Option<ResolvedPackage> {
    if name.is_empty() {
        return None;
    }
    let arr = entry.as_array()?;
    let specifier = arr
        .first()
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())?;
    let version = specifier.rsplit_once('@').map(|(_, v)| v).unwrap_or("");
    // Real bun.lock: ["pkg@ver", url, peer-deps, "sha512-..."] (4 elements)
    // Simplified:    ["pkg@ver", {}, {integrity, resolved}] (3 elements)
    // Try bare SRI integrity string first (real format), then fall back to object.
    let sri = arr
        .iter()
        .rev()
        .find_map(|v| v.as_str().filter(|s| s.starts_with("sha")));
    let fingerprint = if let Some(h) = sri {
        h.to_string()
    } else {
        let info = arr.iter().rev().find(|v| {
            v.is_object() && (v.get("integrity").is_some() || v.get("resolved").is_some())
        });
        let integrity = info
            .and_then(|v| v.get("integrity"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let resolved = info
            .and_then(|v| v.get("resolved"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if integrity.is_empty() {
            resolved.to_string()
        } else {
            integrity.to_string()
        }
    };
    // Derive name from specifier (e.g. "maath@0.6.0" → "maath") rather than
    // the raw map key, which for nested entries like "@react-three/postprocessing/maath"
    // does not match the actual package name.  Fall back to the key for URL
    // specifiers (no clean pkg@ver structure) so the key is authoritative there.
    let pkg_name = specifier
        .rsplit_once('@')
        .map(|(n, _)| n)
        .filter(|n| !n.contains("://"))
        .unwrap_or(name);
    Some(ResolvedPackage {
        name: pkg_name.to_string(),
        version: version.to_string(),
        fingerprint,
        kind: ResolutionKind::Registry,
    })
}

fn parse_document(content: &str) -> Result<serde_json::Value, BunValidationError> {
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

#[cfg(test)]
mod tests;
