//! Every kind of file with a report-only policy as a literal or a variable, on
//! one line or on several, beside an enforced policy.
use super::{CspDirective, CspPolicySet, ParsedOrigin};
use std::fmt::Write;
use std::path::{Path, PathBuf};

fn files(folder: &str) -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/csp-allowed-origins/fixture/header-forms")
        .join(folder);
    let mut files = Vec::new();
    let mut folders = vec![root];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

fn parse(path: &Path) -> CspPolicySet {
    CspPolicySet::parse_file(path, &std::fs::read_to_string(path).unwrap())
}

fn origin(url: &str) -> ParsedOrigin {
    ParsedOrigin::parse(url).unwrap()
}

/// Each policy counts, because a policy that is lost can hide behind another.
#[test]
fn each_file_enforces_only_the_enforced_policies() {
    let mut counts = String::new();
    let mut wrong = Vec::new();
    for path in files("edge") {
        let set = parse(&path);
        let name = path.to_string_lossy().replace('\\', "/");
        let (_, name) = name.split_once("header-forms/").unwrap();
        writeln!(counts, "{name}: {}", set.policies.len()).unwrap();
        for policy in &set.policies {
            let got = [
                (CspDirective::Img, "https://cdn.example.com/a.png"),
                (CspDirective::Img, "https://next.example.com/a.png"),
                (CspDirective::Script, "https://js.example.com/a.js"),
                // `default-src` can be on the line that opens the quote.
                (CspDirective::Font, "https://cdn.example.com/a.woff"),
            ]
            .map(|(directive, url)| policy.allows(directive, &origin(url), &[]));
            if got != [true, false, false, false] {
                wrong.push((name.to_owned(), got));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    insta::assert_snapshot!("header_forms", counts);
}

#[test]
fn a_file_without_a_static_enforced_policy_has_none() {
    let files = files("not-enforced");
    assert_eq!(files.len(), 4);
    for path in files {
        let policy = parse(&path);
        assert!(policy.is_empty(), "{path:?}");
        assert!(policy.left_out_report_only(), "{path:?}");
    }
}
