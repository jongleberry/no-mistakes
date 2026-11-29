use base64::{engine::general_purpose::STANDARD_NO_PAD, Engine as _};
use std::fmt::Write as _;

pub(super) fn checksum_fingerprint(extra: &str) -> Option<String> {
    let mut parts = Vec::new();
    for token in extra.split(',') {
        let Some((algo, digest)) = token.trim().split_once('=') else {
            continue;
        };
        let Some(digest) = canonical_digest(algo, digest) else {
            continue;
        };
        parts.push((algo, digest));
    }
    if parts.is_empty() {
        return None;
    }
    if parts.len() == 1 && parts[0].0 == "sha256" {
        return Some(parts.swap_remove(0).1);
    }
    parts.sort_unstable();
    let mut fingerprint = String::new();
    for (algo, digest) in parts {
        if !fingerprint.is_empty() {
            fingerprint.push(',');
        }
        fingerprint.push_str(algo);
        fingerprint.push('=');
        fingerprint.push_str(&digest);
    }
    Some(fingerprint)
}

fn canonical_digest(algo: &str, digest: &str) -> Option<String> {
    if algo.is_empty() || !algo.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return None;
    }
    // Bundler accepts a 43-character sha256 token plus up to two padding marks.
    if algo == "sha256" {
        if let Some(hex) = sha256_base64_hex(digest) {
            return Some(hex);
        }
    }
    if !digest.is_empty() && digest.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Some(if algo == "sha256" {
            digest.to_ascii_lowercase()
        } else {
            digest.to_string()
        });
    }
    None
}

fn sha256_base64_hex(digest: &str) -> Option<String> {
    let unpadded = digest.trim_end_matches('=');
    if unpadded.len() != 43 || digest.len() - unpadded.len() > 2 {
        return None;
    }
    let standard = unpadded.replace('-', "+").replace('_', "/");
    let mut decoded = [0; 32];
    STANDARD_NO_PAD.decode_slice(standard, &mut decoded).ok()?;
    let mut hex = String::with_capacity(64);
    for byte in decoded {
        write!(hex, "{byte:02x}").ok()?;
    }
    Some(hex)
}

pub(super) fn is_gem_version(version: &str) -> bool {
    let (release, suffix) = match version.split_once('-') {
        Some((release, suffix)) => (release, Some(suffix)),
        None => (version, None),
    };
    let mut segments = release.split('.');
    let Some(first) = segments.next() else {
        return false;
    };
    if first.is_empty() || !first.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }
    if !segments.all(|segment| {
        !segment.is_empty() && segment.bytes().all(|byte| byte.is_ascii_alphanumeric())
    }) {
        return false;
    }
    suffix.is_none_or(|suffix| {
        !suffix.is_empty()
            && !suffix.starts_with('-')
            && !suffix.starts_with('.')
            && !suffix.ends_with('-')
            && !suffix.ends_with('.')
            && suffix.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'.' || byte == b'_'
            })
    })
}
