use crate::matcher;

/// A relative goto needs a concrete project base. Never interpret a sampled
/// pattern or an authority reference as a path on the configured host.
pub fn relative_goto(raw: &str) -> bool {
    !raw.starts_with('/')
        && !raw.contains(['*', '\\'])
        && !raw.contains("${")
        && url::Url::parse(raw) == Err(url::ParseError::RelativeUrlWithoutBase)
}

pub fn navigation_paths(raw: &str, bases: &[String]) -> Vec<String> {
    if raw.starts_with('/') {
        return normalize_url(raw, bases).into_iter().collect();
    }
    if raw.contains("${") {
        return split_origin(raw)
            .filter(|(origin, _)| {
                bases
                    .iter()
                    .filter_map(|base| split_origin(base))
                    .any(|(known, _)| comparable_origin(known) == comparable_origin(origin))
            })
            .map(|(_, path)| path.to_owned())
            .into_iter()
            .collect();
    }
    let mut paths = Vec::new();
    for base in bases {
        let Ok(base) = project_base(base, raw) else {
            continue;
        };
        if !matches!(base.scheme(), "http" | "https") {
            continue;
        }
        let Ok(target) = base.join(raw) else { continue };
        if target.origin() == base.origin() {
            // Route segments use the literal directory spelling. Decode each
            // segment separately so an escaped slash cannot add a route level.
            paths.push(
                target
                    .path()
                    .split('/')
                    .map(route_segment)
                    .collect::<Vec<_>>()
                    .join("/"),
            );
        }
    }
    paths.sort();
    paths.dedup();
    paths
}

fn route_segment(segment: &str) -> std::borrow::Cow<'_, str> {
    let decoded = percent_encoding::percent_decode_str(segment).decode_utf8_lossy();
    if decoded.contains(['/', '?', '#']) {
        return std::borrow::Cow::Borrowed(segment);
    }
    decoded
}

fn project_base(base: &str, raw: &str) -> Result<url::Url, url::ParseError> {
    // A templated port cannot be parsed as a URL, but a relative goto only
    // needs its path. Never use a stand-in host to authorize an absolute URL.
    if base.contains("${") && relative_goto(raw) {
        if let Some((_, path)) = split_origin(base) {
            if !path.contains("${") {
                return url::Url::parse(&format!("https://base.invalid{path}"));
            }
        }
    }
    url::Url::parse(base)
}

pub fn normalize_url(raw: &str, base_urls: &[String]) -> Option<String> {
    if raw.starts_with("//") {
        return None;
    }

    if raw.starts_with('/') {
        return Some(raw.to_string());
    }

    for base_url in base_urls {
        let base = base_url.trim_end_matches('/');
        if let Some(rest) = raw.strip_prefix(base) {
            if rest.is_empty() {
                return Some("/".to_string());
            }
            if rest.starts_with('/') {
                return Some(rest.to_string());
            }
        }
    }

    None
}

/// The origin and the path of an `http(s)` URL: `http://localhost:3000` and
/// `/cart` for `http://localhost:3000/cart`. `None` for any other text.
pub fn split_origin(raw: &str) -> Option<(&str, &str)> {
    let rest = raw
        .strip_prefix("http://")
        .or_else(|| raw.strip_prefix("https://"))?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (origin, path) = raw.split_at(raw.len() - rest.len() + end);
    Some((origin, if path.starts_with('/') { path } else { "/" }))
}

/// An origin in the form to compare: lower case, without a user name or the
/// default port. This is text, because `url::Url` rejects a URL whose port is a
/// placeholder, such as `http://localhost:${port}`.
pub fn comparable_origin(origin: &str) -> String {
    let origin = origin.to_ascii_lowercase();
    let Some((scheme, host)) = origin.split_once("://") else {
        return origin;
    };
    let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
    let default_port = if scheme == "https" { ":443" } else { ":80" };
    let host = host.strip_suffix(default_port).unwrap_or(host);
    format!("{scheme}://{host}")
}

/// Whether no public site can have the host of this origin: `localhost`, a
/// container name such as `web`, a private address or a `.localhost`, `.test`,
/// `.local` or `.internal` name.
pub fn is_local_origin(origin: &str) -> bool {
    let host = origin.split_once("://").map_or(origin, |(_, host)| host);
    let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
    if let Some((address, _)) = host.strip_prefix('[').and_then(|host| host.split_once(']')) {
        return address.parse::<std::net::Ipv6Addr>().is_ok_and(|address| {
            address.is_loopback()
                || address.is_unspecified()
                || address.is_unique_local()
                || address.is_unicast_link_local()
        });
    }
    let host = host.split(':').next().unwrap_or(host);
    if host.contains("${") {
        return false;
    }
    if let Ok(address) = host.parse::<std::net::Ipv4Addr>() {
        return address.is_loopback() || address.is_private() || address.is_unspecified();
    }
    host.rsplit_once('.')
        .is_none_or(|(_, last)| matches!(last, "localhost" | "test" | "local" | "internal"))
}

pub fn is_dynamic_pattern_segment(segment: &str) -> bool {
    segment.starts_with(':')
        || segment == "*"
        || segment == "**"
        || matcher::has_inline_param(segment)
}

pub fn is_ignored(route: &str, ignored: &[String]) -> bool {
    ignored
        .iter()
        .any(|pattern| route == pattern || matcher::matches(route, pattern))
}

pub fn absolutize(path: &std::path::Path) -> anyhow::Result<std::path::PathBuf> {
    if path.is_absolute() {
        Ok(path.to_path_buf())
    } else {
        let cwd = std::env::current_dir()?;
        Ok(cwd.join(path))
    }
}

#[cfg(test)]
mod tests;
