use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::unanalyzable_source;
use std::path::Path;

mod inline_allows;
mod line_counter;
mod max_lines;
mod test_items;

pub use inline_allows::RULE_ID as NO_INLINE_ALLOWS;
pub use max_lines::RULE_ID as MAX_LINES_PER_FILE;
pub use test_items::RULE_ID as NO_INLINE_TESTS;

pub struct RustSourceChecks<'a> {
    pub max_limits: &'a [usize],
    pub inline_tests: bool,
    pub inline_allows: bool,
}

pub fn evaluate(
    root: &Path,
    path: &Path,
    content: &str,
    checks: RustSourceChecks<'_>,
    parse: impl FnOnce(&str) -> syn::Result<syn::File>,
) -> Vec<(Option<usize>, RuleFinding)> {
    let mut findings = Vec::new();
    if !checks.max_limits.is_empty() {
        let code_lines = line_counter::count_code_lines(content);
        for &limit in checks.max_limits {
            if let Some(finding) = max_lines::check_limit(path, root, code_lines, limit) {
                findings.push((Some(limit), finding));
            }
        }
    }
    let needs_inline_tests_parse =
        checks.inline_tests && content.contains("cfg") && content.contains("test");
    let needs_inline_allows_parse = checks.inline_allows && content.contains("allow");
    if needs_inline_tests_parse || needs_inline_allows_parse {
        match parse(content) {
            Ok(parsed) => {
                if needs_inline_tests_parse {
                    findings.extend(
                        test_items::findings_from_parsed(path, root, &parsed)
                            .into_iter()
                            .map(|finding| (None, finding)),
                    );
                }
                if needs_inline_allows_parse {
                    findings.extend(
                        inline_allows::findings_from_parsed(path, root, &parsed)
                            .into_iter()
                            .map(|finding| (None, finding)),
                    );
                }
            }
            Err(error) => {
                for (requested, rule) in [
                    (needs_inline_tests_parse, NO_INLINE_TESTS),
                    (needs_inline_allows_parse, NO_INLINE_ALLOWS),
                ] {
                    if requested {
                        findings.push((
                            None,
                            unanalyzable_source(
                                root,
                                path,
                                rule,
                                format!("cannot parse Rust: {error}"),
                            ),
                        ));
                    }
                }
            }
        }
    }
    findings
}

#[cfg(test)]
mod tests;
