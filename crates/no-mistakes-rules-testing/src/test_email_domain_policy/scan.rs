use super::{
    email_domain, encoding, message, read_language_source, relative_slash_path, CompiledOptions,
    Path, RuleFinding, RuleSources, PREFILTER_SKIPS, RULE_ID,
};
use memchr::memchr2;

pub trait AuditSink: Sync {
    fn checked(&self, path: &Path);
    fn suppress(&self, matches: &mut dyn Iterator<Item = bool>) -> bool;
}

pub fn check_file_with_sources(
    root: &Path,
    path: &Path,
    opts: &CompiledOptions,
    sources: &impl RuleSources,
    audit: Option<&dyn AuditSink>,
) -> Vec<RuleFinding> {
    let rel = relative_slash_path(root, path);
    if !opts.extensions.iter().any(|ext| rel.ends_with(ext)) {
        return Vec::new();
    }
    let Some(content) = read_language_source(sources, path) else {
        return Vec::new();
    };
    if let Some(audit) = audit {
        audit.checked(path);
    }
    if !opts.domain_needles.is_empty()
        && !content.contains('&')
        && content.is_ascii()
        && !contains_any_ascii_ignore_case(content.as_bytes(), &opts.domain_needles)
    {
        PREFILTER_SKIPS.with(|skips| skips.set(skips.get() + 1));
        return Vec::new();
    }
    scan_email_lines(&rel, &content, opts, audit)
}

pub fn scan_email_lines(
    rel: &str,
    content: &str,
    opts: &CompiledOptions,
    audit: Option<&dyn AuditSink>,
) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    for (index, line) in content.lines().enumerate() {
        let decoded = encoding::decode(line);
        let mut previous_end = 0;
        for found in opts.email.find_iter(&decoded.text) {
            let prefix = &decoded.text[previous_end..found.end()];
            previous_end = found.end();
            let matched = decoded.original(line, found.range());
            let domain = email_domain(found.as_str());
            if !opts.banned_domains.contains(&domain) || is_url_host(prefix, found.as_str()) {
                continue;
            }
            let mut allowed_matches = opts.allowed.iter().map(|allowed| allowed.is_match(matched));
            let suppressed = if let Some(audit) = audit {
                audit.suppress(&mut allowed_matches)
            } else {
                allowed_matches.any(|matched| matched)
            };
            if suppressed {
                continue;
            }
            findings.push(RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: rel.to_string(),
                line: index + 1,
                message: message(rel, &domain, opts.replacement.as_deref()),
                import: Some(matched.to_string()),
                target: Some(domain),
            });
        }
    }
    findings
}

fn contains_any_ascii_ignore_case(haystack: &[u8], needles: &[Box<[u8]>]) -> bool {
    needles.iter().any(|needle| {
        if needle.is_empty() {
            return true;
        }
        let first_lo = needle[0].to_ascii_lowercase();
        let first_up = needle[0].to_ascii_uppercase();
        let mut offset = 0;
        while offset + needle.len() <= haystack.len() {
            let Some(relative) = memchr2(first_lo, first_up, &haystack[offset..]) else {
                return false;
            };
            let start = offset + relative;
            let Some(slice) = haystack.get(start..start + needle.len()) else {
                return false;
            };
            if slice.eq_ignore_ascii_case(needle) {
                return true;
            }
            offset = start + 1;
        }
        false
    })
}

// Parse only through this match so another address on the line stays independent.
fn is_url_host(prefix: &str, matched: &str) -> bool {
    let Some((_, host)) = matched.split_once('@') else {
        return false;
    };
    let token = prefix
        .rsplit(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '`' | '<' | '>'))
        .next()
        .unwrap_or_default();
    let Some((before, authority)) = token.rsplit_once("://") else {
        return false;
    };
    if authority.contains(['/', '?', '#', '\\']) {
        return false;
    }
    let scheme = before
        .rsplit(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '+' | '-' | '.'))
        .next()
        .unwrap_or_default();
    let candidate = &token[before.len() - scheme.len()..];
    url::Url::parse(candidate).is_ok_and(|url| {
        url.scheme() != "mailto"
            && url
                .host_str()
                .is_some_and(|name| name.eq_ignore_ascii_case(host))
    })
}
