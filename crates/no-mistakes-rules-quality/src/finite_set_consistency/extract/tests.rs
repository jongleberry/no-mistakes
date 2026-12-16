use super::super::{CallFacts, FiniteSetInputs, LiteralFacts, SetSpec, Target};
use super::{
    extract_path_regex_set, extract_set_with_sources, extract_sql_enum, extract_ts_string_union,
    ExtractedSet,
};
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

fn fixture_root(name: &str) -> PathBuf {
    no_mistakes_ts_facts::path_norm::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/finite-set-consistency")
            .join(name),
    )
}

#[test]
fn extraction_helpers_parse_blank_lines_and_escaped_quotes() {
    assert_eq!(
        extract_ts_string_union(
            r#"type RouteName =
  | "users"

  | "billing"
  | "a\"b";
"#,
            "RouteName"
        ),
        BTreeSet::from([
            "a\"b".to_string(),
            "billing".to_string(),
            "users".to_string()
        ])
    );
    assert_eq!(
        extract_sql_enum(
            "CREATE TYPE route_name AS ENUM ('can''t', 'users');",
            "route_name"
        ),
        BTreeSet::from(["can't".to_string(), "users".to_string()])
    );
}

#[test]
fn string_union_extraction_ignores_semicolons_inside_literals() {
    assert_eq!(
        extract_ts_string_union(r#"type RouteName = "a;b" | "c";"#, "RouteName"),
        BTreeSet::from(["a;b".to_string(), "c".to_string()])
    );
    assert_eq!(
        extract_ts_string_union(
            r#"type RouteName = 'single;quoted' | `template\`;still quoted` | "done";
const ignored = "ignored";
"#,
            "RouteName",
        ),
        BTreeSet::from([
            "done".to_string(),
            "single;quoted".to_string(),
            "template`;still quoted".to_string()
        ])
    );
}

#[test]
fn extraction_helpers_stop_semicolonless_unions_before_declare() {
    assert_eq!(
        extract_ts_string_union(
            r#"type RouteName =
  | "users"
declare const ignored: "ignored"
"#,
            "RouteName"
        ),
        BTreeSet::from(["users".to_string()])
    );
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
fn string_union_extraction_does_not_require_semicolons() {
    assert_eq!(
        extract_ts_string_union("type RouteName = 'users' | 'billing'\n", "RouteName"),
        BTreeSet::from(["billing".to_string(), "users".to_string()])
    );
}

#[test]
fn string_union_extraction_stops_before_following_declarations() {
    let source = r#"
type RouteName = "users" | "billing"
export const LABELS = { users: "Users" };
"#;

    assert_eq!(
        extract_ts_string_union(source, "RouteName"),
        BTreeSet::from(["billing".to_string(), "users".to_string()])
    );
}

#[test]
fn string_union_extraction_handles_crlf_before_following_declaration() {
    let source = std::fs::read_to_string(fixture_root("fixture").join("src/crlf-union.ts"))
        .unwrap()
        .replace("\r\n", "\n")
        .replace('\n', "\r\n");

    assert_eq!(
        extract_ts_string_union(&source, "RouteName"),
        BTreeSet::from(["billing".to_string(), "users".to_string()])
    );
}

#[test]
fn string_union_extraction_stops_before_blank_lines_and_declaration_keywords() {
    assert_eq!(
        extract_ts_string_union(
            "type RouteName = 'users'\n\nconst x = 'ignored'",
            "RouteName"
        ),
        BTreeSet::from(["users".to_string()])
    );

    for keyword in [
        "import",
        "const",
        "let",
        "var",
        "type",
        "interface",
        "class",
        "enum",
        "function",
    ] {
        let source = format!("type RouteName = 'users'\n{keyword} Next = 'ignored'");
        assert_eq!(
            extract_ts_string_union(&source, "RouteName"),
            BTreeSet::from(["users".to_string()]),
            "keyword {keyword} should terminate the union"
        );
    }
}

#[test]
fn string_union_extraction_ignores_commented_literals() {
    let source = r#"
type RouteName =
  | "users"
  // | "legacy"
  | "billing" /* "example" */
"#;

    assert_eq!(
        extract_ts_string_union(source, "RouteName"),
        BTreeSet::from(["billing".to_string(), "users".to_string()])
    );
}

#[test]
fn string_union_extraction_ignores_commented_matching_aliases() {
    let source = r#"
// type RouteName = "legacy"
type RouteName = "users" | "billing"
"#;

    assert_eq!(
        extract_ts_string_union(source, "RouteName"),
        BTreeSet::from(["billing".to_string(), "users".to_string()])
    );
}

#[test]
fn string_union_extraction_ignores_matching_alias_text_inside_literals() {
    let source = r#"
const docs = 'type RouteName = "legacy"';
const escapedDocs = "type RouteName = \"escaped\"";
const templateDocs = `type RouteName = "template"`;
type RouteName = "users" | "billing";
"#;

    assert_eq!(
        extract_ts_string_union(source, "RouteName"),
        BTreeSet::from(["billing".to_string(), "users".to_string()])
    );
}

#[test]
fn string_union_extraction_supports_ts_single_quote_escapes() {
    assert_eq!(
        extract_ts_string_union(r#"type RouteName = 'can\'t' | 'users';"#, "RouteName"),
        BTreeSet::from(["can't".to_string(), "users".to_string()])
    );
}

#[test]
fn string_union_extraction_supports_template_literal_members() {
    assert_eq!(
        extract_ts_string_union(r#"type RouteName = `users` | `billing`;"#, "RouteName"),
        BTreeSet::from(["billing".to_string(), "users".to_string()])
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
fn object_extraction_preserves_repository_relative_error_files() {
    let root = fixture_root("fixture");
    let spec = SetSpec {
        name: "missing".to_string(),
        file: "src/missing.ts".to_string(),
        kind: "ts-string-union".to_string(),
        target: "RouteName".to_string(),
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

#[test]
fn extract_set_supports_const_object_property_specs() {
    let root = fixture_root("fixture");
    let spec = SetSpec {
        file: "src/types.ts".to_string(),
        kind: "ts-const-object-property".to_string(),
        target: "ROUTE_META".to_string(),
        property: "slug".to_string(),
        ..Default::default()
    };
    let extracted = extract_set(&root, &spec, &[], &[]).unwrap();

    assert!(extracted.values.contains("users"));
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
