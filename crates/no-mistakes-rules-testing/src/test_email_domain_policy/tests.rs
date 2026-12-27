use super::domain::email_domain;
use super::scan::scan_email_lines;
use super::*;
use crate::test_support::{discover_files, test_case_path, FsSources};
use no_mistakes_rule_kernel::finding::{sort_findings, RuleFinding};
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::read_language_source;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    test_case_path("rules/test-email-domain-policy/unit-fixture").join(name)
}

fn scan(root: &Path, opts: &Options, files: &[PathBuf]) -> Result<Vec<RuleFinding>> {
    if opts.banned_domains.as_ref().is_none_or(Vec::is_empty) {
        return Ok(Vec::new());
    }
    let compiled = compile_options(opts)?;
    let mut findings: Vec<RuleFinding> = files
        .par_iter()
        .flat_map(|path| {
            check_file_with_sources(root, path, &compiled, &FsSources::default(), None)
        })
        .collect();
    sort_findings(&mut findings);
    Ok(findings)
}

fn check_file(root: &Path, path: &Path, opts: &CompiledOptions) -> Vec<RuleFinding> {
    check_file_with_sources(root, path, opts, &FsSources::default(), None)
}

fn compiled() -> CompiledOptions {
    compile_options(&Options {
        banned_domains: Some(vec!["example.com".to_string()]),
        allowed_email_patterns: vec![
            r"(?i)^tests(?:\+[a-z0-9._%${}-]+|%2b[a-z0-9._%${}-]+)(?:@|%40)example\.com$"
                .to_string(),
        ],
        replacement: Some("tests+<hash>@example.com".to_string()),
        extensions: Vec::new(),
    })
    .unwrap()
}

fn findings(name: &str, path: &str) -> Vec<RuleFinding> {
    let root = fixture(name);
    let file = root.join(path);
    check_file(&root, &file, &compiled())
}

#[test]
fn rejects_raw_and_encoded_banned_domains() {
    let findings = findings("raw", "src/send.test.mts");

    assert_eq!(findings.len(), 3, "{findings:#?}");
    assert!(findings
        .iter()
        .all(|finding| finding.target.as_deref() == Some("example.com")));
    assert!(findings[0].message.contains("tests+<hash>@example.com"));
}

#[test]
fn rejects_jsx_files_by_default() {
    let findings = findings("react", "src/send.jsx");

    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].target.as_deref(), Some("example.com"));
}

#[test]
fn allows_configured_pattern_urls_and_longer_domains() {
    let findings = findings("allowed", "src/send.test.mts");

    assert!(findings.is_empty(), "{findings:#?}");
}

#[test]
fn skips_unconfigured_extensions() {
    let findings = findings("skipped", "images/photo.png");
    assert!(findings.is_empty(), "{findings:#?}");
}

#[test]
fn empty_banned_domains_is_noop() {
    let root = fixture("empty");
    let file = root.join("src/send.test.mts");
    let findings = scan(&root, &Options::default(), &[file]).unwrap();
    assert!(findings.is_empty(), "{findings:#?}");
}

#[test]
fn covers_custom_extensions_no_replacement_invalid_regex_and_missing_files() {
    let root = fixture("custom");
    let file = root.join("fixtures/email.fixture");

    let opts = Options {
        banned_domains: Some(vec!["example.com.".to_string()]),
        allowed_email_patterns: Vec::new(),
        replacement: None,
        extensions: vec![".fixture".to_string()],
    };
    let findings = scan(
        &root,
        &opts,
        &[file.clone(), root.join("fixtures/missing.fixture")],
    )
    .unwrap();
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(
        findings[0].message,
        "fixtures/email.fixture: test email fixtures must not use `example.com`"
    );

    let invalid = Options {
        banned_domains: Some(vec!["example.com".to_string()]),
        allowed_email_patterns: vec!["[".to_string()],
        replacement: None,
        extensions: Vec::new(),
    };
    assert!(compile_options(&invalid).is_err());

    assert_eq!(email_domain("not-an-email"), "");
    assert_eq!(email_domain("person%40EXAMPLE%2ECOM%26otp"), "example.com");
}

#[test]
fn prefilter_preserves_fixture_findings() {
    let roots = [
        fixture("raw"),
        fixture("react"),
        fixture("allowed"),
        fixture("skipped"),
        fixture("empty"),
        fixture("custom"),
        fixture("unicode"),
        fixture("no-domain"),
        test_case_path("rules/test-email-domain-policy/fixture"),
    ];
    let default_opts = compiled();
    let custom_opts = compile_options(&Options {
        banned_domains: Some(vec!["example.com.".to_string()]),
        allowed_email_patterns: Vec::new(),
        replacement: None,
        extensions: vec![".fixture".to_string()],
    })
    .unwrap();
    for root in roots {
        let files = discover_files(&root);
        let opts = if root.ends_with("custom") {
            &custom_opts
        } else {
            &default_opts
        };
        for path in &files {
            let filtered = check_file_with_sources(&root, path, opts, &FsSources::default(), None);
            let rel = relative_slash_path(&root, path);
            if !opts.extensions.iter().any(|ext| rel.ends_with(ext)) {
                assert!(filtered.is_empty(), "{}", path.display());
                continue;
            }
            let Some(content) = read_language_source(&FsSources::default(), path) else {
                assert!(filtered.is_empty(), "{}", path.display());
                continue;
            };
            let unfiltered = scan_email_lines(&rel, &content, opts, None);
            assert_eq!(filtered, unfiltered, "{}", path.display());
        }
    }
}

#[test]
fn invalid_utf8_still_reports_banned_domain() {
    let root = test_case_path("rules/test-email-domain-policy/invalid-utf8");
    let findings = check_file(&root, &root.join("send.test.ts"), &compiled());
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].line, 2);
    assert_eq!(findings[0].target.as_deref(), Some("example.com"));
}

#[test]
fn non_ascii_source_disables_the_domain_prefilter() {
    let opts = compile_options(&Options {
        banned_domains: Some(vec!["okta.com".to_string()]),
        allowed_email_patterns: Vec::new(),
        replacement: None,
        extensions: Vec::new(),
    })
    .unwrap();
    let root = fixture("unicode");
    let path = root.join("src/send.test.mts");
    let filtered = check_file(&root, &path, &opts);
    let content = read_language_source(&FsSources::default(), &path).expect("unicode fixture");
    let unfiltered = scan_email_lines("src/send.test.mts", &content, &opts, None);
    assert_eq!(filtered, unfiltered);
    assert_eq!(filtered.len(), 1, "{filtered:?}");
    assert_eq!(filtered[0].target.as_deref(), Some("okta.com"));
}

#[test]
fn prefilter_skips_ascii_files_without_domain_needles() {
    super::PREFILTER_SKIPS.with(|skips| skips.set(0));
    let root = fixture("no-domain");
    let path = root.join("src/send.test.mts");
    let findings = check_file(&root, &path, &compiled());
    assert!(findings.is_empty(), "{findings:?}");
    assert!(
        super::PREFILTER_SKIPS.with(|skips| skips.get()) >= 1,
        "ASCII files without a banned-domain label must skip the email regex"
    );
}

#[test]
fn empty_first_label_disables_the_domain_prefilter() {
    let opts = compile_options(&Options {
        banned_domains: Some(vec![".".to_string()]),
        allowed_email_patterns: Vec::new(),
        replacement: None,
        extensions: Vec::new(),
    })
    .unwrap();
    assert!(opts.domain_needles.is_empty());
}

#[test]
fn skips_only_credential_hosts() {
    let hits = findings("urls", "contact.test.txt");
    let addresses: Vec<_> = hits
        .iter()
        .filter_map(|hit| hit.import.as_deref())
        .collect();
    assert_eq!(
        addresses,
        [
            "plain@example.com",
            "encoded%40example.com",
            "contact@example.com",
            "path@example.com",
            "query@example.com"
        ]
    );
}

#[test]
fn skips_only_credential_hosts_and_preserves_usernames() {
    let hits = findings("credentials", "login.txt");
    let addresses: Vec<_> = hits
        .iter()
        .filter_map(|hit| hit.import.as_deref())
        .collect();
    assert_eq!(
        addresses,
        [
            "contact@example.com",
            "same@example.com",
            "encoded%40example.com",
            "contact@example.com",
            "encoded%40example.com",
            "other%40example.com",
            "plain@example.com",
        ]
    );
}

#[test]
fn reports_addresses_next_to_urls() {
    for (file, expected) in [
        ("links.md", &[1, 2, 3, 4, 5, 6, 7][..]),
        ("contacts.csv", &[1, 2, 3][..]),
    ] {
        let hits = findings("neighbours", file);
        let lines: Vec<_> = hits.iter().map(|hit| hit.line).collect();
        assert_eq!(lines, expected, "{file}");
    }
    let hits = findings("encoded", "login.txt");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].import.as_deref(), Some("encoded%40example.com"));
}
