use super::super::super::super::http_evidence::static_client_path;
use ruff_python_ast::{FStringPartRef, InterpolatedStringElement};

// The shared TypeScript route matcher uses :param for an interpolation.
// Keep a distinct sentinel until the authority and query have been removed.
pub(super) fn template(value: &ruff_python_ast::FStringValue) -> String {
    let mut raw = String::new();
    for part in value {
        match part {
            FStringPartRef::Literal(s) => raw.push_str(&s.value),
            FStringPartRef::FString(f) => {
                for element in &f.elements {
                    match element {
                        InterpolatedStringElement::Literal(s) => raw.push_str(&s.value),
                        InterpolatedStringElement::Interpolation(_) => raw.push('\0'),
                    }
                }
            }
        }
    }
    raw
}

// Keep host evidence separate from path evidence. A fixed external host rules
// out a local call even when the receiver or path cannot be resolved.
fn absolute(raw: &str) -> Result<Option<String>, ()> {
    let (scheme, rest) = raw
        .split_once("://")
        .unwrap_or_else(|| ("https", &raw[2..]));
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    // Only a complete port hole is independent of the hostname.
    let host = authority.strip_suffix(":\0").unwrap_or(authority);
    if host.contains('\0') {
        return Err(());
    }
    let origin = format!("{scheme}://{host}/");
    static_client_path(&origin, true).ok_or(())?;
    if static_client_path(&origin, false).is_none() {
        return Ok(None);
    }
    Ok(Some(format!("/{path}")))
}

fn is_absolute(raw: &str) -> bool {
    raw.starts_with("//") || raw.split_once("://").is_some_and(|(s, _)| !s.contains('/'))
}

// An unverified receiver may be a mapping. Only URL-shaped templates
// justify a warning, including a dynamic base followed by a path.
pub(super) fn looks_like_url(raw: &str) -> bool {
    raw.starts_with('/') || raw.starts_with("\0/") || is_absolute(raw)
}

pub(super) fn local_path(raw: &str, base: Option<&str>) -> Result<Option<String>, ()> {
    let raw = raw.split(['?', '#']).next().unwrap_or_default();
    if raw.starts_with('\0') {
        return Err(());
    }
    let path = if is_absolute(raw) {
        let Some(path) = absolute(raw)? else {
            return Ok(None);
        };
        base.ok_or(())?;
        path
    } else {
        let base = base.ok_or(())?.split(['?', '#']).next().unwrap_or_default();
        let prefix = if base.is_empty() {
            String::new()
        } else if is_absolute(base) {
            let Some(prefix) = absolute(base)? else {
                return Ok(None);
            };
            prefix
        } else {
            return Err(());
        };
        if prefix.contains('\0') {
            return Err(());
        }
        format!(
            "{}/{}",
            prefix.trim_end_matches('/'),
            raw.trim_start_matches('/')
        )
    };
    // The route matcher understands a whole parameter segment. Treating
    // v{version} as v:param would silently miss literal routes like /v1.
    if path
        .split('/')
        .any(|part| part.contains('\0') && part != "\0")
    {
        return Err(());
    }
    static_client_path(&path.replace('\0', ":param"), false)
        .map(Some)
        .ok_or(())
}

// A formatted value can contain slashes and can match fixed route segments.
// The shared matcher accepts ** on the caller side. Keep the surrounding
// segments and never turn a completely unknown destination into a route.
pub(super) fn candidates(raw: &str, base: Option<&str>) -> Result<Option<String>, ()> {
    let raw = raw.split(['?', '#']).next().unwrap_or_default();
    let (origin, path) = if is_absolute(raw) {
        let start = raw.find("://").map_or(2, |i| i + 3);
        raw.split_at(raw[start..].find('/').map_or(raw.len(), |i| start + i))
    } else {
        ("", raw)
    };
    let uncertain = unknown_origin(raw);
    // An absolute request overrides the client base even when its host is unknown.
    let base = if uncertain { base.map(|_| "") } else { base };
    let origin = if uncertain { "" } else { origin };
    let mut known = false;
    let widened = path
        .split('/')
        .map(|part| {
            if part.contains('\0') {
                "**"
            } else {
                known |= !part.is_empty();
                part
            }
        })
        .collect::<Vec<_>>()
        .join("/");
    let result = local_path(&format!("{origin}{widened}"), base)?;
    if result.is_some() && !known && (uncertain || path.contains('\0')) {
        return Err(());
    }
    Ok(result)
}

pub(super) fn unknown_origin(raw: &str) -> bool {
    let raw = raw.split(['?', '#']).next().unwrap_or_default();
    raw.starts_with('\0') || (is_absolute(raw) && absolute(raw).is_err())
}
