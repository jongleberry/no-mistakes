use super::{parse, strings};

fn config(rule_sql_include: &str) -> String {
    format!(
        r#"
projects:
  tenant:
    root: apps/[tenant]
    include: ["src/**"]
    postgres:
      sqlInclude: ["sql/**"]
      schemaCatalogPath: sql/catalog.json
      executors:
        importSpecifier: "@example/db"
rules:
  - rule: postgres-no-offset
    projects: [tenant]
{rule_sql_include}"#
    )
}

#[test]
fn a_bracket_project_root_is_a_folder_in_every_postgres_pattern() {
    let config = parse(&config("")).unwrap();
    assert_eq!(
        strings(&config, 0, "sqlInclude"),
        ["apps/[[]tenant[]]/sql/**"]
    );
    // A path, not a glob.
    assert_eq!(
        config.rules[0].options["schemaCatalogPath"],
        "apps/[tenant]/sql/catalog.json"
    );
}
