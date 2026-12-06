use super::append_images;
use crate::yaml_document::Document;

#[test]
fn parallel_image_alias_budget_stops_and_reports_unanalyzable() {
    let source = "\
defs:
  a: &a
    - uses: docker://alpine@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef
  b: &b
    - parallel: *a
    - parallel: *a
  c: &c
    - parallel: *b
    - parallel: *b
  d: &d
    - parallel: *c
    - parallel: *c
  e: &e
    - parallel: *d
    - parallel: *d
  f: &f
    - parallel: *e
    - parallel: *e
  g: &g
    - parallel: *f
    - parallel: *f
  h: &h
    - parallel: *g
    - parallel: *g
  i: &i
    - parallel: *h
    - parallel: *h
  j: &j
    - parallel: *i
    - parallel: *i
  k: &k
    - parallel: *j
    - parallel: *j
  l: &l
    - parallel: *k
    - parallel: *k
  m: &m
    - parallel: *l
    - parallel: *l
  n: &n
    - parallel: *m
    - parallel: *m
  o: &o
    - parallel: *n
    - parallel: *n
  p: &p
    - parallel: *o
    - parallel: *o
  q: &q
    - parallel: *p
    - parallel: *p
  r: &r
    - parallel: *q
    - parallel: *q
jobs:
  build:
    steps:
      - parallel: *r
";
    let (doc, incomplete) = Document::parse_with_comments(source);
    assert_eq!(incomplete, None);
    let mut findings = Vec::new();
    append_images(&doc, ".github/workflows/ci.yml", &mut findings);
    assert!(
        findings.iter().any(|finding| {
            finding.target.as_deref() == Some("unanalyzable")
                && finding
                    .message
                    .contains("YAML image traversal exceeded its budget")
        }),
        "expected budget diagnostic, got {findings:?}"
    );
    assert!(findings.len() < 100_000);
}

#[test]
fn parallel_image_alias_byte_budget_stops_and_reports_unanalyzable() {
    let huge_image = format!("docker://example.com/{}:latest", "a".repeat(40_000));
    let mut source = format!("x-defs:\n  base: &base\n    - uses: {huge_image}\n  container: &container postgres:17\njobs:\n  build:\n    steps:\n");
    for _ in 0..40 {
        source.push_str("      - parallel: *base\n");
    }
    source.push_str("  later:\n    container: redis:7\n    services:\n      cache:\n        image: memcached:1\n    steps:\n      - uses: docker://alpine:3\n      - uses: docker://skipped:1\n");
    source.push_str("  later-alias:\n    container: *container\n");
    let (doc, incomplete) = Document::parse_with_comments(&source);
    assert_eq!(incomplete, None);
    let mut findings = Vec::new();
    append_images(&doc, ".github/workflows/ci.yml", &mut findings);
    let unanalyzable: Vec<_> = findings
        .iter()
        .filter(|finding| finding.target.as_deref() == Some("unanalyzable"))
        .collect();
    assert_eq!(unanalyzable.len(), 1);
    assert!(unanalyzable[0]
        .message
        .contains("YAML image traversal exceeded its budget"));
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("redis:7")));
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("memcached:1")));
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("alpine:3")));
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("postgres:17")));
    assert!(!findings
        .iter()
        .any(|finding| finding.message.contains("skipped:1")));
    let image_findings = findings.len() - unanalyzable.len() - 4;
    assert!((20..40).contains(&image_findings), "got {image_findings}");
}

#[test]
fn wide_alias_step_mapping_charges_field_scan_budget() {
    let mut source = String::from("x-defs:\n  wide: &wide\n    uses: docker://alpine@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n");
    for i in 0..400 {
        source.push_str(&format!("    k{i}: v{i}\n"));
    }
    source.push_str("  leaf: &leaf\n    - *wide\n    - *wide\n  mid: &mid\n    - parallel: *leaf\n    - parallel: *leaf\njobs:\n  build:\n    steps:\n");
    for _ in 0..100 {
        source.push_str("      - parallel: *mid\n");
    }
    let (doc, incomplete) = Document::parse_with_comments(&source);
    assert_eq!(incomplete, None);
    let mut findings = Vec::new();
    append_images(&doc, ".github/workflows/ci.yml", &mut findings);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].target.as_deref(), Some("unanalyzable"));
    assert!(findings[0]
        .message
        .contains("YAML image traversal exceeded its budget"));
}

#[test]
fn value_level_uses_alias_charges_alias_finding_byte_budget() {
    let huge_image = format!("docker://example.com/{}:latest", "a".repeat(40_000));
    let mut source = format!("x-defs:\n  img: &img {huge_image}\njobs:\n  build:\n    steps:\n");
    for _ in 0..40 {
        source.push_str("      - uses: *img\n");
    }
    let (doc, incomplete) = Document::parse_with_comments(&source);
    assert_eq!(incomplete, None);
    let mut findings = Vec::new();
    append_images(&doc, ".github/workflows/ci.yml", &mut findings);
    let unanalyzable: Vec<_> = findings
        .iter()
        .filter(|finding| finding.target.as_deref() == Some("unanalyzable"))
        .collect();
    assert_eq!(unanalyzable.len(), 1);
    let image_findings = findings.len() - unanalyzable.len();
    assert!((20..40).contains(&image_findings), "got {image_findings}");
}
