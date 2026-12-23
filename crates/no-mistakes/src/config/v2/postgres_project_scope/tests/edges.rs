use super::super::narrow::{literal_project_root, prefix_pattern, root_prefix};
use super::{parse, SHARED};
use crate::config::v2::schema::NoMistakesConfig;

fn list(config: &NoMistakesConfig, index: usize, key: &str) -> Vec<String> {
    config.rules[index].options[key]
        .as_sequence()
        .unwrap_or_else(|| panic!("{key} should be a list"))
        .iter()
        .map(|value| value.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn agreeing_projects_union_includes_and_keep_the_first_factory_order() {
    let config = parse(
        r#"
projects:
  a:
    include: ["src/a/**"]
    postgres:
      executors:
        importSpecifier: "@example/db"
        factoryNames: [write, read]
  b:
    include: ["src/b/**"]
    postgres:
      executors:
        importSpecifier: "@example/db"
        factoryNames: [read, write]
rules:
  - rule: postgres-no-offset
    projects: [a, b]
    include: ["src/b/queries/**"]
  - rule: postgres-no-offset
    projects: [a]
    include: ["src/a/**"]
"#,
    )
    .unwrap();
    assert_eq!(list(&config, 0, "executorFactoryNames"), ["write", "read"]);
    assert_eq!(config.rules[0].include, ["src/b/queries/**"]);
    assert_eq!(config.rules[1].include, ["src/a/**"]);
    assert_eq!(list(&config, 1, "executorFactoryNames"), ["write", "read"]);
}

#[test]
fn dot_root_does_not_prefix_and_empty_pattern_is_the_root() {
    let config = parse(
        r#"
projects:
  db:
    root: "."
    postgres:
      schemaCatalogPath: catalog.json
      sqlInclude: ["migrations/**"]
      executors:
        importSpecifier: "@example/db"
rules:
  - rule: postgres-no-offset
    projects: [db]
"#,
    )
    .unwrap();
    assert_eq!(config.rules[0].options["schemaCatalogPath"], "catalog.json");
    assert_eq!(list(&config, 0, "sqlInclude"), ["migrations/**"]);
    assert_eq!(root_prefix(Some(".")), None);
    assert_eq!(root_prefix(Some("/")), None);
    assert_eq!(prefix_pattern(Some("backend"), ""), "backend");
}

#[test]
fn repository_root_glob_and_dot_segments_stay_inside_the_project() {
    let rooted = parse(
        r#"
projects:
  db:
    include: ["/**"]
    postgres:
      executors:
        importSpecifier: "@example/db"
rules:
  - rule: postgres-no-offset
    projects: [db]
    include: ["services/**"]
"#,
    )
    .unwrap();
    assert_eq!(rooted.rules[0].include, ["services/**"]);
    let dotted = parse(
        r#"
projects:
  db:
    root: backend
    include: ["services/**"]
    postgres:
      executors:
        importSpecifier: "@example/db"
rules:
  - rule: postgres-no-offset
    projects: [db]
    include: ["services/./api/**"]
"#,
    )
    .unwrap();
    assert_eq!(dotted.rules[0].include, ["services/./api/**"]);
}

#[test]
fn null_options_inherit_and_null_include_is_an_empty_list() {
    let null_options = parse(
        r#"
projects:
  db:
    postgres:
      executors:
        importSpecifier: "@example/db"
rules:
  - rule: postgres-no-offset
    projects: [db]
    options: null
"#,
    )
    .unwrap();
    assert_eq!(
        null_options.rules[0].options["importSpecifier"],
        "@example/db"
    );
    let null_include = parse(
        r#"
projects:
  db:
    include: ["services/**"]
    postgres:
      executors:
        importSpecifier: "@example/db"
rules:
  - rule: postgres-no-offset
    projects: [db]
    options:
      include: null
"#,
    )
    .unwrap();
    assert_eq!(
        null_include.rules[0].options["importSpecifier"],
        "@example/db"
    );
    assert!(null_include.rules[0].options["include"].is_null());
}

#[test]
fn malformed_options_unknown_projects_and_unproven_globs_are_errors() {
    let cases = [
        (
            r#"
projects:
  db:
    postgres:
      executors:
        importSpecifier: "@example/db"
rules:
  - rule: postgres-no-offset
    projects: [db, missing]
"#,
            "missing",
        ),
        (
            r#"
projects:
  db:
    postgres:
      executors:
        importSpecifier: "@example/db"
rules:
  - rule: postgres-no-offset
    projects: [db]
    options: [1]
"#,
            "options must be a mapping",
        ),
        (
            r#"
projects:
  db:
    include: ["services/**"]
    postgres:
      executors:
        importSpecifier: "@example/db"
rules:
  - rule: postgres-no-offset
    projects: [db]
    options:
      include: "services/**"
"#,
            "options.include must be a list of globs",
        ),
        (
            r#"
projects:
  db:
    postgres:
      sqlInclude: ["migrations/**"]
      executors:
        importSpecifier: "@example/db"
rules:
  - rule: postgres-no-offset
    projects: [db]
    options:
      sqlInclude: "migrations/**"
"#,
            "options.sqlInclude must be a list of globs",
        ),
        (
            r#"
projects:
  db:
    include: ["services/**"]
    postgres:
      executors:
        importSpecifier: "@example/db"
rules:
  - rule: postgres-no-offset
    projects: [db]
    options:
      include: ["services/../other/**"]
"#,
            "options.include",
        ),
        (
            r#"
projects:
  db:
    root: backend
    include: ["services/**"]
    postgres:
      executors:
        importSpecifier: "@example/db"
rules:
  - rule: postgres-no-offset
    projects: [db]
    include: ["../../outside/**"]
"#,
            "escapes the project root",
        ),
    ];
    for (yaml, needle) in cases {
        let error = parse(yaml).unwrap_err().to_string();
        assert!(error.contains(needle), "{error}");
    }
}

#[test]
fn duplicate_factory_and_type_names_synthesize_one_selector_each() {
    let config = parse(
        r#"
projects:
  db:
    postgres:
      executors:
        importSpecifier: "@example/db"
        factoryNames: [beginTransaction, beginTransaction]
        typeNames: [TransactionQuery, TransactionQuery]
effects:
  postgres:
    project: db
"#,
    )
    .unwrap();
    let returned: Vec<_> = config.effects["postgres"]
        .returned_executors
        .iter()
        .map(|selector| selector.export.as_str())
        .collect();
    let typed: Vec<_> = config.effects["postgres"]
        .typed_executors
        .iter()
        .map(|selector| selector.export.as_str())
        .collect();
    assert_eq!(returned, ["beginTransaction"]);
    assert_eq!(typed, ["TransactionQuery"]);
}

#[test]
fn the_same_name_in_factory_names_and_type_names_is_an_error() {
    let error = parse(
        r#"
projects:
  db:
    postgres:
      executors:
        importSpecifier: "@example/db"
        factoryNames: [beginTransaction]
        typeNames: [beginTransaction]
effects:
  postgres:
    project: db
"#,
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("factoryNames"), "{error}");
    assert!(error.contains("typeNames"), "{error}");
    assert!(error.contains("beginTransaction"), "{error}");
}

#[test]
fn a_bracket_project_root_is_a_folder_in_every_pattern() {
    let shared = SHARED.replace("root: backend", "root: apps/[tenant]");
    let config = parse(&shared).unwrap();
    assert_eq!(
        list(&config, 0, "sqlInclude"),
        ["apps/[[]tenant[]]/migrations/**"]
    );
    // A path, not a glob.
    assert_eq!(
        config.rules[0].options["schemaCatalogPath"],
        "apps/[tenant]/data-stores/psql/schema-snapshot/catalog.json"
    );
}

#[test]
fn a_rule_pattern_that_repeats_a_bracket_root_names_the_folder() {
    // The rule's pattern after config load, or the error.
    let load = |root: &str, key: &str, pattern: &str| {
        let shared = SHARED.replace("root: backend", &format!("root: \"{root}\""));
        parse(&format!(
            "{shared}    options:\n      {key}: [\"{pattern}\"]\n"
        ))
        .map(|config| list(&config, 1, key).remove(0))
        .map_err(|error| error.to_string())
    };
    let kept = |pattern: &str| Ok(pattern.to_string());
    for (key, folder) in [("include", "services"), ("sqlInclude", "migrations")] {
        let escaped = format!("apps/[[]tenant[]]/{folder}/[ab]/**");
        let tenant = |pattern: String| load("apps/[tenant]", key, &pattern);
        assert_eq!(tenant(escaped.clone()), kept(&escaped));
        assert_eq!(
            tenant(format!("apps/[tenant]/{folder}/[ab]/**")),
            Ok(escaped)
        );
        // `[user-id]` is not even a valid character class.
        assert_eq!(
            load(
                "apps/[user-id]",
                key,
                &format!("apps/[user-id]/{folder}/**")
            ),
            Ok(format!("apps/[[]user-id[]]/{folder}/**"))
        );
        for unproven in [
            format!("apps/t/{folder}/**"),
            format!("apps/[tenant]s/{folder}/**"),
            format!("./apps/[tenant]/{folder}/**"),
            format!("apps/[tenant]/{folder}/../**"),
        ] {
            let error = tenant(unproven.clone()).unwrap_err();
            let expected = format!("options.{key} `{unproven}` is not a proven narrower glob");
            assert!(error.contains(&expected), "{error}");
        }
        let invalid = format!("apps/[tenant]/{folder}/[");
        assert_eq!(
            tenant(invalid.clone()).unwrap_err(),
            format!("postgres-require-query-annotation options.{key} contains invalid glob `{invalid}`: error parsing glob '{invalid}': unclosed character class; missing ']'")
        );
    }
    for (pattern, expected) in [
        ("apps/[tenant]", "apps/[[]tenant[]]"),
        ("apps/[tenant]/**/old/**", "apps/[[]tenant[]]/**/old/**"),
        ("apps/[tenants]/**", "apps/[tenants]/**"),
        ("**/*.test.*", "**/*.test.*"),
    ] {
        assert_eq!(load("apps/[tenant]", "exclude", pattern), kept(expected));
    }
}

#[test]
fn a_repeated_root_is_read_as_the_project_that_it_narrows() {
    let roots = [None, Some("apps/[a]"), Some("apps/[a]/[b]")].map(|root| root.map(String::from));
    let pattern = "apps/[a]/[b]/[c]/**";
    for (allowed, expected) in [
        ("apps/[[]a[]]/[[]b[]]/**", "apps/[[]a[]]/[[]b[]]/[c]/**"),
        ("apps/[[]a[]]/[b]/**", "apps/[[]a[]]/[b]/[c]/**"),
        // A project without a root wrote this glob itself, so its brackets are a class.
        ("apps/[a]/**", pattern),
        ("elsewhere/**", "apps/[[]a[]]/[[]b[]]/[c]/**"),
    ] {
        let allowed = [allowed.to_string()];
        assert_eq!(literal_project_root(&roots, pattern, &allowed), expected);
    }
}
