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
        let mut hosts = url_hosts(&decoded.text).peekable();
        for found in opts.email.find_iter(&decoded.text) {
            while hosts.next_if(|&start| start <= found.start()).is_some() {}
            let matched = decoded.original(line, found.range());
            let domain = email_domain(found.as_str());
            if !opts.banned_domains.contains(&domain)
                || hosts
                    .peek()
                    .is_some_and(|&start| start < found.end() && found.as_str().contains('@'))
            {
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

// Match the final userinfo separator in the complete authority. An earlier
// address may itself be the username, even when it has the same domain.
fn url_hosts(line: &str) -> impl Iterator<Item = usize> + '_ {
    line.match_indices("://").filter_map(|(colon, _)| {
        let scheme = line[..colon]
            .rsplit(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '+' | '-' | '.'))
            .next()?;
        let start = colon + 3;
        // A single quote can occur inside credentials. Strip surrounding prose
        // punctuation only at the end of the URL token, before parsing the URL.
        let token = line[start..]
            .split(|c: char| c.is_whitespace() || matches!(c, '"' | '`' | '<' | '>'))
            .next()?
            .trim_end_matches(['\'', ')', ']', ',', ';', '.']);
        let candidate = &line[colon - scheme.len()..start + token.len()];
        let url = url::Url::parse(candidate).ok()?;
        let authority = token
            .split(|c| matches!(c, '/' | '?' | '#') || (c == '\\' && url.is_special()))
            .next()?;
        let separator = authority.rfind('@')?;
        (url.scheme() != "mailto"
            && url.has_host()
            && (!url.username().is_empty() || url.password().is_some()))
        .then_some(start + separator + 1)
    })
}
