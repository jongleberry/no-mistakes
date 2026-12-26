use super::Document;

#[test]
fn plain_radix_scalars_respect_sign_and_range() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/yaml/scalar-radix.yml"
    ));
    let doc = Document::parse_with_scalars(source).expect("valid yaml");
    let root = doc.roots()[0];

    for (field, expected) in [
        ("binary", "0b10"),
        ("signed_binary", "-0b10"),
        ("signed_hex", "+0x1a"),
        ("signed_oct", "-0o7"),
        ("negative_limit", "-0x80000000000000000000000000000000"),
    ] {
        let value = doc.field(root, field).expect(field);
        assert_eq!(doc.scalar(value), None, "{field}");
        assert_eq!(doc.scalar_or_primitive(value), Some(expected), "{field}");
    }
    for (field, expected) in [
        ("negative_overflow", "-0x80000000000000000000000000000001"),
        ("quoted", "+0x1a"),
        ("misplaced_sign", "0b+10"),
    ] {
        let value = doc.field(root, field).expect(field);
        assert_eq!(doc.scalar(value), Some(expected), "{field}");
    }
}

#[test]
fn plain_scalars_outside_the_numeric_range_remain_strings() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/yaml/scalar-overflow.yml"
    ));
    let doc = Document::parse_with_scalars(source).expect("valid yaml");
    let root = doc.roots()[0];

    for (field, expected) in [
        ("hex", "0x100000000000000000000000000000000"),
        ("oct", "0o4000000000000000000000000000000000000000000"),
        ("decimal", "1e999"),
    ] {
        let value = doc.field(root, field).expect(field);
        assert_eq!(doc.scalar(value), Some(expected), "{field}");
    }
}

#[test]
fn plain_scalars_preserve_document_markers_and_distinguish_primitives() {
    let source = "\
dash: ---
dots: ...
version: 1.2.3
quoted_bool: \"true\"
quoted_num: \"42\"
quoted_null: \"null\"
bool_t: true
bool_f: FALSE
null_t: ~
null_word: null
int_val: -42
hex_val: 0x1a
oct_val: 0o755
float_val: 1.5e2
inf_val: -.Inf
nan_val: .NaN
not_hex: 0x
not_oct: 0o9
lead_zero: 01
signed_lead_zero: -01
zero_int: 0
zero_float: 0.5
";
    let doc = Document::parse_with_scalars(source).expect("valid yaml");
    let root = doc.roots()[0];

    for (key, expected) in [
        ("dash", "---"),
        ("dots", "..."),
        ("version", "1.2.3"),
        ("quoted_bool", "true"),
        ("quoted_num", "42"),
        ("quoted_null", "null"),
        ("not_hex", "0x"),
        ("not_oct", "0o9"),
        ("lead_zero", "01"),
        ("signed_lead_zero", "-01"),
    ] {
        let val = doc.field(root, key).expect(key);
        assert_eq!(doc.scalar(val), Some(expected), "{key}");
        assert_eq!(doc.scalar_or_primitive(val), Some(expected), "{key}");
    }
    for (key, expected) in [
        ("bool_t", Some("true")),
        ("bool_f", Some("false")),
        ("null_t", None),
        ("null_word", None),
        ("int_val", Some("-42")),
        ("zero_int", Some("0")),
        ("zero_float", Some("0.5")),
        ("hex_val", Some("0x1a")),
        ("oct_val", Some("0o755")),
        ("float_val", Some("1.5e2")),
        ("inf_val", Some("-.Inf")),
        ("nan_val", Some(".NaN")),
    ] {
        let val = doc.field(root, key).expect(key);
        assert_eq!(doc.scalar(val), None, "{key} should not be a string");
        assert_eq!(doc.scalar_or_primitive(val), expected, "{key}");
    }
}

#[test]
fn explicit_tags_merges_and_lenient_parsing_behave_as_expected() {
    let source = "\
base1: &b1
  a: !!bool true
  b: !!int 7
  c: !!null \"\"
  d: !!str 99
  e: !local 42
  f: !<tag:example.com,2026:raw> 42
base2: &b2
  g: ok
merged_seq:
  <<: [*b1, *b2]
merged_single:
  <<: *b2
arr: [1, 2]
";
    let doc = Document::parse_with_scalars(source).expect("valid yaml");
    let root = doc.roots()[0];
    let merged_seq = doc.field(root, "merged_seq").unwrap();
    let (_, a_val) = doc.field_pair_merged(merged_seq, "a").unwrap();
    assert_eq!(doc.scalar_or_primitive(a_val), Some("true"));
    let (_, d_val) = doc.field_pair_merged(merged_seq, "d").unwrap();
    assert_eq!(doc.scalar(d_val), Some("99"));
    let (_, e_val) = doc.field_pair_merged(merged_seq, "e").unwrap();
    assert_eq!(doc.scalar_or_primitive(e_val), Some("42"));
    let (_, f_val) = doc.field_pair_merged(merged_seq, "f").unwrap();
    assert_eq!(doc.scalar(f_val), Some("42"));
    assert!(doc.field_pair_merged(merged_seq, "g").is_some());
    let merged_single = doc.field(root, "merged_single").unwrap();
    assert!(doc.field_pair_merged(merged_single, "g").is_some());

    let arr = doc.field(root, "arr").unwrap();
    assert!(doc.mapping(arr).is_none());
    assert!(doc.sequence(root).is_none());
    assert!(doc.scalar_or_primitive(arr).is_none());

    // Self-referential merge hits the depth guard without recursing forever.
    let cycle = "a: &a\n  <<: *a\n";
    let cycle_doc = Document::parse(cycle).expect("valid yaml");
    let a = cycle_doc.field(cycle_doc.roots()[0], "a").unwrap();
    assert!(cycle_doc.field_pair_merged(a, "missing").is_none());

    // Lenient parsing keeps nodes parsed before an error.
    let broken = Document::parse_lenient("good: 1\nbad: [\n");
    assert_eq!(broken.roots().len(), 1);
    assert!(Document::parse("bad: [").is_none());
}

#[test]
fn shared_merge_paths_cache_misses_and_keep_precedence() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/yaml/merge-reuse.yml"
    ));
    let doc = Document::parse_with_scalars(source).expect("valid yaml");
    let root = doc.roots()[0];
    let choice = doc.field(root, "choice").expect("choice mapping");
    let direct = doc.field(root, "direct").expect("direct mapping");
    let mut misses = rustc_hash::FxHashSet::default();

    let (_, value) = doc
        .field_pair_merged_in(choice, "name", false, 0, &mut misses)
        .expect("inherited field");
    assert_eq!(doc.scalar(value), Some("inherited"));
    assert_eq!(misses.len(), 4);

    let (_, value) = doc
        .last_field_pair_merged(direct, "name")
        .expect("direct field");
    assert_eq!(doc.scalar(value), Some("direct"));

    let classified = doc.field(root, "classified").expect("classified mapping");
    let (_, value) = doc
        .field_pair_merged(classified, "name")
        .expect("plain merge field");
    assert_eq!(doc.scalar(value), Some("inherited"));

    let mixed = doc.field(root, "mixed").expect("mixed merge");
    let (_, value) = doc
        .field_pair_merged(mixed, "name")
        .expect("mapping after scalar");
    assert_eq!(doc.scalar(value), Some("inherited"));
}

#[test]
fn single_document_error_preserves_empty_multi_doc_and_syntax_locations() {
    let empty = Document::parse_single_with_scalars("# comment only\n")
        .err()
        .expect("empty yaml");
    assert_eq!(empty, super::SingleDocumentError::Empty);
    assert_eq!(empty.line(), 1);
    assert_eq!(empty.syntax_line(), 1);

    let multi = Document::parse_single_with_scalars("a: 1\n---\nb: 2\n")
        .err()
        .expect("multiple documents");
    assert_eq!(multi, super::SingleDocumentError::MultipleDocuments(3));
    assert_eq!(multi.line(), 3);
    assert_eq!(multi.syntax_line(), 1);

    let syntax =
        Document::parse_single_with_scalars("name: broken\non: push\npermissions: {}\njobs: [}\n")
            .err()
            .expect("syntax error");
    assert_eq!(
        syntax,
        super::SingleDocumentError::Syntax {
            document_start: 1,
            error_line: 4,
        }
    );
    assert_eq!(syntax.line(), 1);
    assert_eq!(syntax.syntax_line(), 4);
}

#[test]
fn comment_and_block_scalar_ranges_respects_comment_buffer_limit() {
    let overflow = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/github-actions-pinned-hash/fixture/cases/many-comments/.github/workflows/ci.yml"
    ));
    let clean = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/github-actions-pinned-hash/fixture/cases/buffered-comments-clean/.github/workflows/ci.yml"
    ));
    assert!(super::comment_and_block_scalar_ranges(overflow).is_none());
    let ranges = super::comment_and_block_scalar_ranges(clean).expect("100 comments parse");
    let comments = ranges
        .iter()
        .filter(|range| matches!(range, super::SourceRange::Comment(_)))
        .count();
    assert_eq!(comments, 101);
}

#[test]
fn flow_sequence_empty_explicit_key_matches_flow_mapping() {
    let cases = [
        (
            "flow-empty-explicit-key",
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../test-cases/codebase-analysis/yaml/flow-empty-explicit-key.yml"
            )),
        ),
        (
            "flow-explicit-key-clean",
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../test-cases/codebase-analysis/yaml/flow-explicit-key-clean.yml"
            )),
        ),
    ];
    for (name, source) in cases {
        let doc = Document::parse_with_scalars(source).expect(name);
        let root = doc.roots()[0];
        for (field, expected_value) in [("empty_pair", None), ("empty_key_value", Some("value"))] {
            let seq = doc.field(root, field).expect(field);
            let items = doc.sequence(seq).expect(field);
            assert_eq!(items.len(), 1, "{name}:{field}");
            let pairs = doc.mapping(items[0]).expect(field);
            assert_eq!(pairs.len(), 2, "{name}:{field}");
            assert_eq!(doc.scalar(pairs[0]), None, "{name}:{field} empty key");
            assert_eq!(
                doc.scalar_or_primitive(pairs[0]),
                None,
                "{name}:{field} empty key"
            );
            assert_eq!(doc.scalar(pairs[1]), expected_value, "{name}:{field}");
        }
        assert!(
            super::comment_and_block_scalar_ranges(source).is_some(),
            "{name} comment scan"
        );
    }
}
