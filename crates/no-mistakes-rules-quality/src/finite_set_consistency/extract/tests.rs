use super::super::{CallFacts, FiniteSetInputs, LiteralFacts, SetSpec, Target};
use super::{extract_path_regex_set, extract_set_with_sources, sql_enum, ExtractedSet};
use crate::markdown_link_display_text::tests::FileSources;
use no_mistakes_rule_kernel::{finding::RuleFinding, source_access::RuleSources};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::Arc,
};

struct TestInputs;

impl FiniteSetInputs for TestInputs {
    fn read_path(&self, path: &Path) -> Result<Arc<str>, Arc<std::io::Error>> {
        FileSources.read_path(path)
    }

    fn parse_yaml_path(&self, path: &Path) -> Result<Arc<serde_yaml::Value>, String> {
        let source = FileSources
            .read_path(path)
            .map_err(|error| error.to_string())?;
        serde_yaml::from_str(&source)
            .map(Arc::new)
            .map_err(|error| error.to_string())
    }

    fn parse_json_path(&self, path: &Path) -> Result<Arc<serde_json::Value>, String> {
        let source = FileSources
            .read_path(path)
            .map_err(|error| error.to_string())?;
        let text = source.strip_prefix('\u{FEFF}').unwrap_or(&source);
        serde_json::from_str(text)
            .map(Arc::new)
            .map_err(|error| error.to_string())
    }

    fn calls(&self, _: &Path) -> Option<CallFacts<'_>> {
        None
    }
    fn literal_set(&self, _: &Path, _: &Target) -> Option<LiteralFacts<'_>> {
        None
    }
    fn suppress(&self, _: &Path, _: &mut Vec<RuleFinding>) {}
    fn record_extraction(&self) {}
}

fn extract_set(
    root: &Path,
    spec: &SetSpec,
    files: &[PathBuf],
    target_roots: &[PathBuf],
) -> anyhow::Result<ExtractedSet> {
    extract_set_with_sources(root, spec, files, target_roots, &TestInputs)
}

fn extract_sql_enum(source: &str, target: &str) -> BTreeSet<String> {
    let found = sql_enum::extract(source, target);
    assert!(found.ambiguous.is_empty(), "{found:?}");
    found.values
}

fn fixture_root(name: &str) -> PathBuf {
    no_mistakes_ts_facts::path_norm::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/finite-set-consistency")
            .join(name),
    )
}

#[test]
fn sql_enum_extraction_ignores_commented_matching_definitions() {
    let source = r#"
-- CREATE TYPE route_name AS ENUM ('legacy');
CREATE TYPE route_name AS ENUM ('users', 'billing');
"#;

    assert_eq!(
        extract_sql_enum(source, "route_name"),
        BTreeSet::from(["billing".to_string(), "users".to_string()])
    );
}

#[test]
fn sql_enum_extraction_ignores_block_commented_matching_definitions() {
    let source = r#"
/* CREATE TYPE route_name AS ENUM ('legacy'); */
CREATE TYPE route_name AS ENUM ('users', 'billing');
"#;

    assert_eq!(
        extract_sql_enum(source, "route_name"),
        BTreeSet::from(["billing".to_string(), "users".to_string()])
    );
}

#[test]
fn sql_enum_extraction_preserves_comment_token_boundaries() {
    assert_eq!(
        extract_sql_enum(
            "CREATE/* comment */TYPE route_name AS ENUM ('users')",
            "route_name"
        ),
        BTreeSet::from(["users".to_string()])
    );
}

#[test]
fn sql_enum_extraction_ignores_semicolons_inside_labels() {
    assert_eq!(
        extract_sql_enum(
            "CREATE TYPE route_name AS ENUM ('a;b', 'can''t');",
            "route_name"
        ),
        BTreeSet::from(["a;b".to_string(), "can't".to_string()])
    );
}

#[test]
fn sql_enum_names_may_be_quoted_and_qualified() {
    let source = r#"
CREATE TYPE public.route_name AS ENUM ('users');
CREATE TYPE "Audience" AS ENUM ('staff');
CREATE TYPE "app"."audience" AS ENUM ('guest');
"#;
    let one = |label: &str| BTreeSet::from([label.to_string()]);
    assert_eq!(extract_sql_enum(source, "route_name"), one("users"));
    assert_eq!(extract_sql_enum(source, "public.route_name"), one("users"));
    assert_eq!(extract_sql_enum(source, "ROUTE_NAME"), one("users"));
    assert_eq!(extract_sql_enum(source, "Audience"), one("staff"));
    assert_eq!(extract_sql_enum(source, "app.audience"), one("guest"));
    assert!(extract_sql_enum(source, "other.route_name").is_empty());
    assert!(extract_sql_enum(source, "not a name").is_empty());
}

#[test]
fn an_sql_enum_in_two_schemas_is_ambiguous_without_a_schema() {
    let source = "\nCREATE TYPE a.kind AS ENUM ('x');\nCREATE TYPE b.kind AS ENUM ('y');\n";
    let found = sql_enum::extract(source, "kind");
    assert_eq!(found.line, 2);
    assert!(found.values.is_empty());
    assert_eq!(
        found.ambiguous,
        BTreeSet::from(["a.kind".to_string(), "b.kind".to_string()])
    );
    let found = sql_enum::extract(source, "b.kind");
    assert_eq!((found.line, found.ambiguous.len()), (3, 0));
    assert_eq!(found.values, BTreeSet::from(["y".to_string()]));
}

#[test]
fn an_unqualified_sql_enum_is_selected_beside_a_schema_qualified_one() {
    let source = "CREATE TYPE status AS ENUM ('a');\nCREATE TYPE audit.status AS ENUM ('b');\n";
    assert_eq!(
        extract_sql_enum(source, "status"),
        BTreeSet::from(["a".to_string()])
    );
    assert_eq!(
        extract_sql_enum(source, "audit.status"),
        BTreeSet::from(["b".to_string()])
    );
}

#[test]
fn sql_enum_scan_reads_each_sql_file_once() {
    use super::super::{scan, Comparison, Options, ScanInput};
    use no_mistakes_rule_kernel::config::analysis_policy::EffectiveRuleAnalysis;
    use std::cell::Cell;

    struct CountingInputs(Cell<usize>);
    impl FiniteSetInputs for CountingInputs {
        fn read_path(&self, path: &Path) -> Result<Arc<str>, Arc<std::io::Error>> {
            self.0.set(self.0.get() + 1);
            TestInputs.read_path(path)
        }
        fn parse_yaml_path(&self, path: &Path) -> Result<Arc<serde_yaml::Value>, String> {
            TestInputs.parse_yaml_path(path)
        }
        fn parse_json_path(&self, path: &Path) -> Result<Arc<serde_json::Value>, String> {
            TestInputs.parse_json_path(path)
        }
        fn calls(&self, path: &Path) -> Option<CallFacts<'_>> {
            TestInputs.calls(path)
        }
        fn literal_set(&self, path: &Path, key: &Target) -> Option<LiteralFacts<'_>> {
            TestInputs.literal_set(path, key)
        }
        fn suppress(&self, root: &Path, findings: &mut Vec<RuleFinding>) {
            TestInputs.suppress(root, findings);
        }
        fn record_extraction(&self) {}
    }

    let root = fixture_root("forms");
    let opts = Options {
        sets: vec![
            SetSpec {
                name: "quoted".to_string(),
                file: "db/enums.sql".to_string(),
                kind: "sql-enum".to_string(),
                target: "quoted".to_string(),
                ..Default::default()
            },
            SetSpec {
                name: "qualified".to_string(),
                file: "db/enums.sql".to_string(),
                kind: "sql-enum".to_string(),
                target: "public.qualified".to_string(),
                ..Default::default()
            },
        ],
        comparisons: vec![Comparison {
            left: "quoted".to_string(),
            right: "qualified".to_string(),
            mode: "equal-set".to_string(),
            message: None,
        }],
    };
    let inputs = CountingInputs(Cell::new(0));
    let output = scan(ScanInput {
        root: &root,
        policy: EffectiveRuleAnalysis::default(),
        opts: &opts,
        files: &[],
        target_roots: &[],
        inputs: &inputs,
        path_files: &[],
    })
    .unwrap();
    assert!(output.findings.is_empty(), "{:?}", output.findings);
    assert!(output.advisories.is_empty(), "{:?}", output.advisories);
    assert_eq!(inputs.0.get(), 1);
}

#[test]
fn an_sql_enum_in_a_string_is_no_declaration() {
    let source = r#"
COMMENT ON TYPE status IS 'Was CREATE TYPE legacy.status AS ENUM (''old'')';
CREATE TYPE public.status AS ENUM ('open');
SELECT $$CREATE TYPE audit.status AS ENUM ('read')$$;
DO $$ BEGIN RAISE NOTICE 'Was CREATE TYPE billing.status AS ENUM ('; END $$;
"#;
    let open = BTreeSet::from(["open".to_string()]);
    assert_eq!(extract_sql_enum(source, "status"), open);
    assert!(extract_sql_enum(source, "legacy.status").is_empty());
}

#[test]
fn an_sql_enum_that_the_parser_leaves_unread_is_found_in_the_text() {
    let source = r#"\connect app
CREATE TYPE status AS ENUM ('open');
CREATE TYPE {{schema}}.other AS ENUM ('a');
DO $$ BEGIN
  -- CREATE TYPE kind AS ENUM ('commented');
  CREATE TYPE app.kind AS ENUM ('it''s');
EXCEPTION WHEN duplicate_object THEN NULL;
END $$;
"#;
    let found = sql_enum::extract(source, "status");
    assert_eq!(found.line, 2);
    assert_eq!(found.values, BTreeSet::from(["open".to_string()]));
    let found = sql_enum::extract(source, "kind");
    assert_eq!(found.line, 6);
    assert_eq!(found.values, BTreeSet::from(["it's".to_string()]));
}

#[test]
fn an_unclosed_sql_enum_proves_no_label() {
    assert!(extract_sql_enum("CREATE TYPE status AS ENUM ('open'", "status").is_empty());
    assert!(extract_sql_enum("CREATE TYPE other AS ENUM ('a')", "missing").is_empty());
}

#[test]
fn sql_enum_line_is_case_insensitive_and_skips_comments() {
    let sql = "-- CREATE TYPE status AS ENUM ('x');\n\ncreate type status as enum ('a');\n";
    assert_eq!(sql_enum::extract(sql, "status").line, 3);
    assert_eq!(sql_enum::extract(sql, "other").line, 1);
}

#[test]
fn a_missing_source_file_is_an_error() {
    let root = fixture_root("fixture");
    let spec = SetSpec {
        name: "missing".to_string(),
        file: "db/missing.sql".to_string(),
        kind: "sql-enum".to_string(),
        target: "route_name".to_string(),
        ..Default::default()
    };

    assert!(extract_set(&root, &spec, &[], &[]).is_err());
}

#[test]
fn path_regex_set_uses_spec_file_when_present() {
    let root = fixture_root("fixture");
    let files = vec![root.join("src/routes/users.ts")];
    let spec = SetSpec {
        name: "routes".to_string(),
        file: "routes-index".to_string(),
        kind: "path-regex-capture".to_string(),
        pattern: r#"^src/routes/([^/]+)\.ts$"#.to_string(),
        ..Default::default()
    };
    let extracted = extract_path_regex_set(&root, &spec, &files, &[]).unwrap();

    assert_eq!(extracted.file, "routes-index");
    assert_eq!(extracted.values, BTreeSet::from(["users".to_string()]));
}

#[test]
fn path_regex_set_matches_project_relative_paths() {
    let root = fixture_root("fixture");
    let project_root = root.join("packages/app");
    let files = vec![project_root.join("src/routes/users.ts")];
    let spec = SetSpec {
        name: "routes".to_string(),
        file: "routes-index".to_string(),
        kind: "path-regex-capture".to_string(),
        pattern: r#"^src/routes/([^/]+)\.ts$"#.to_string(),
        ..Default::default()
    };
    let extracted = extract_path_regex_set(&root, &spec, &files, &[project_root]).unwrap();

    assert_eq!(extracted.values, BTreeSet::from(["users".to_string()]));
}

fn spec(strip_prefix: &str, exclude_prefix: &str) -> SetSpec {
    SetSpec {
        file: "pnpm-workspace.yaml".to_string(),
        kind: "yaml-sequence".to_string(),
        key: "minimumReleaseAgeExclude".to_string(),
        strip_prefix: strip_prefix.to_string(),
        exclude_prefix: exclude_prefix.to_string(),
        ..Default::default()
    }
}

fn set(strip_prefix: &str, exclude_prefix: &str) -> BTreeSet<String> {
    let root = fixture_root("fixture");
    extract_set(&root, &spec(strip_prefix, exclude_prefix), &[], &[])
        .unwrap()
        .values
}

#[test]
fn strip_prefix_strips_matching_values_and_drops_non_matching_ones() {
    assert_eq!(
        set("@acme/", ""),
        BTreeSet::from(["api".to_string(), "web".to_string(), "cli".to_string()]),
    );
    // "@acme/web" and "@acme/cli" do not carry the "@acme/a" prefix, so
    // stripPrefix drops them rather than leaving them unstripped.
    assert_eq!(set("@acme/a", ""), BTreeSet::from(["pi".to_string()]));
}

#[test]
fn exclude_prefix_drops_matching_values_and_keeps_the_rest() {
    assert_eq!(
        set("", "@acme/w"),
        BTreeSet::from(["@acme/api".to_string(), "@acme/cli".to_string()])
    );
    // Every member carries the prefix, so the whole set is excluded rather
    // than silently passing an empty-set comparison; pair with minSize: 1.
    assert!(set("", "@acme/").is_empty());
}

#[test]
fn strip_prefix_and_exclude_prefix_compose_in_that_order() {
    assert_eq!(
        set("@acme/", "c"),
        BTreeSet::from(["api".to_string(), "web".to_string()])
    );
}

#[test]
fn json_files_with_long_keys_parse_as_json_and_malformed_json_reports_json_error() {
    let root = fixture_root("sources");
    let expected = BTreeSet::from(["alpha".to_string(), "beta".to_string()]);
    for (kind, key, wanted) in [
        ("yaml-sequence", "items", &expected),
        ("yaml-string-selector", "items.[]", &expected),
        (
            "yaml-string-selector",
            "items.0",
            &BTreeSet::from(["alpha".to_string()]),
        ),
    ] {
        let spec = SetSpec {
            name: "items".to_string(),
            file: "data-long-key.json".to_string(),
            kind: kind.to_string(),
            key: key.to_string(),
            ..Default::default()
        };
        let extracted = extract_set(&root, &spec, &[], &[]).unwrap();
        assert_eq!(&extracted.values, wanted, "{kind} {key}");
    }

    let broken = SetSpec {
        name: "brokenJson".to_string(),
        file: "data-malformed.json".to_string(),
        kind: "yaml-string-selector".to_string(),
        key: "items.[]".to_string(),
        ..Default::default()
    };
    let error = extract_set(&root, &broken, &[], &[])
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("could not parse data-malformed.json as JSON"),
        "{error}"
    );
}

#[test]
fn sql_enum_guarded_labels_preserve_quotes_and_reject_partial_lists() {
    let source = std::fs::read_to_string(fixture_root("sql-labels").join("guarded.sql")).unwrap();
    let file = sql_enum::parse(&source);
    let sky = file.find("Sky");
    assert_eq!(sky.line, 5);
    assert_eq!(
        sky.values,
        BTreeSet::from(["it's".into(), "mist--blue".into()])
    );
    let empty = file.find("empty_sky");
    assert_eq!(empty.line, 6);
    assert!(!empty.incomplete && empty.values.is_empty());
    assert!(file.find("broken_sky").incomplete);
    let dusk = file.find("dusk");
    assert_eq!(dusk.line, 9);
    assert_eq!(
        dusk.values,
        BTreeSet::from(["blue".into(), "it's".into(), "grey".into()])
    );
}

fn extract_yaml_sequence(source: &str, key: &str) -> BTreeSet<String> {
    serde_yaml::from_str(source).map_or_else(
        |_| BTreeSet::new(),
        |value| super::extract_yaml_sequence_value(&value, key),
    )
}

#[test]
fn config_set_extractors_cover_edge_cases() {
    assert!(extract_yaml_sequence(":", "packages").is_empty());
    assert!(extract_yaml_sequence("packages: nope", "packages").is_empty());
    assert!(extract_yaml_sequence("updates: []", "updates.0.exclude").is_empty());
    assert_eq!(
        extract_yaml_sequence("packages:\n  - one\n  - 2\n", "packages"),
        BTreeSet::from(["one".to_string()])
    );

    assert!(extract_yaml_sequence("packages:\n  nested: []\n", "packages.0").is_empty());
}
