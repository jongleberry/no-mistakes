//! Every kind of file with a report-only policy as a literal or a variable, on
//! one line or on several, beside an enforced policy.
use super::{CspDirective, CspPolicySet, ParsedOrigin};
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

fn allows(policy: &CspPolicySet, directive: CspDirective, url: &str) -> bool {
    policy.allows(directive, &ParsedOrigin::parse(url).unwrap(), &[])
}

#[test]
fn each_file_enforces_only_the_enforced_policy() {
    let files = files("edge");
    assert_eq!(files.len(), 27);
    let mut wrong = Vec::new();
    for path in files {
        let policy = parse(&path);
        let got = [
            allows(&policy, CspDirective::Img, "https://cdn.example.com/a.png"),
            allows(&policy, CspDirective::Img, "https://next.example.com/a.png"),
            // `default-src` can be on the line that opens the quote.
            allows(
                &policy,
                CspDirective::Font,
                "https://cdn.example.com/a.woff",
            ),
        ];
        if got != [true, false, false] {
            wrong.push((path, got));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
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
