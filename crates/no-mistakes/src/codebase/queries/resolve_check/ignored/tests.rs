use super::super::batch::{batch_report, compute_many};
use super::super::{
    batch_report_from_prepared_facts, PreparedResolveCheckResolution, ResolveCheckArgs,
};
use super::git_path;
use crate::codebase::queries::render::render;
use crate::codebase::queries::shared::resolve_targets;
use crate::codebase::ts_source::facts::{collect_ts_facts, TsFactPlan};
use crate::test_support::{git_add_all, git_add_force, git_init, materialize_gitignore_fixture};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn ignored_fixture() -> TempDir {
    let fixture = materialize_gitignore_fixture("resolve-check-ignored");
    let nested = fixture.path().join("src/nested");
    std::fs::rename(nested.join(".gitignore.fixture"), nested.join(".gitignore")).unwrap();
    fixture
}

fn repository() -> TempDir {
    let fixture = ignored_fixture();
    git_init(fixture.path());
    git_add_all(fixture.path());
    git_add_force(fixture.path(), &["src/tracked.ts"]);
    fixture
}

fn args(root: &Path, files: &[&str]) -> ResolveCheckArgs {
    ResolveCheckArgs {
        files: files.iter().map(PathBuf::from).collect(),
        root: Some(root.to_path_buf()),
        tsconfig: None,
        format: None,
        json: false,
    }
}

fn report(root: &Path, files: &[&str]) -> serde_json::Value {
    serde_json::to_value(batch_report(compute_many(&args(root, files)).unwrap())).unwrap()
}

/// `specifier status` for each row, with the ignored file and rule.
fn rows(file_report: &serde_json::Value) -> Vec<String> {
    let text = |value: &serde_json::Value| value.as_str().unwrap().to_string();
    file_report["imports"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            let summary = format!("{} {}", text(&row["specifier"]), text(&row["status"]));
            let by = &row["ignoredBy"];
            if by.is_null() {
                return summary;
            }
            assert!(row.get("resolved").is_none());
            format!(
                "{summary} {} {}:{} {}",
                text(&by["path"]),
                text(&by["source"]),
                by["line"],
                text(&by["pattern"])
            )
        })
        .collect()
}

const GENERATED: &str = "ignored src/generated.mts .gitignore:1 generated.mts";

#[test]
fn an_import_of_an_ignored_file_is_ignored_and_names_the_rule() {
    let fixture = repository();
    let value = report(fixture.path(), &["src/main.ts", "src/second.ts"]);
    let main = &value["results"][0];
    let expected = [
        format!("./generated.mts {GENERATED}"),
        "./generated.mts resolved".to_string(),
        "./fresh.mts ignored src/fresh.mts .gitignore:2 fresh.mts".to_string(),
        "./built/bundle ignored src/built/bundle.js .gitignore:7 built/".to_string(),
        "./nested/local ignored src/nested/local.ts src/nested/.gitignore:1 local.ts".to_string(),
        "@gen/types ignored src/gen/types.ts .gitignore:8 gen/".to_string(),
        "@fixture/pkg ignored packages/pkg/lib/index.js .gitignore:9 *.js".to_string(),
        format!("./generated.mjs {GENERATED}"),
        format!("./generated.mts {GENERATED}"),
        "./kept resolved".to_string(),
        "./tracked resolved".to_string(),
        "./shadow resolved".to_string(),
        "@fixture/main-only unresolved".to_string(),
        "@fixture/aliased unresolved".to_string(),
        "./missing unresolved".to_string(),
        "./typo.js unresolved".to_string(),
        "./negated.mts unresolved".to_string(),
        "./decl-only.mjs unresolved".to_string(),
        "./built unresolved".to_string(),
        "./${}.mts unresolved".to_string(),
        "./fresh.worker.js ignored src/fresh.worker.js .gitignore:9 *.js".to_string(),
        "./missing.worker.js unresolved".to_string(),
        "./output.json unknown".to_string(),
    ];
    assert_eq!(rows(main), expected);
    assert_eq!(
        main["unresolved"],
        serde_json::json!([
            "@fixture/main-only",
            "@fixture/aliased",
            "./missing",
            "./typo.js",
            "./negated.mts",
            "./decl-only.mjs",
            "./built",
            "./${}.mts",
            "./missing.worker.js"
        ])
    );
    // A file whose only misses are ignored passes.
    assert_eq!(value["results"][1]["allResolve"], true);
    assert_eq!(value["unresolvedFiles"], serde_json::json!(["src/main.ts"]));
}

#[test]
fn text_formats_name_the_rule_and_paths_leave_the_row_out() {
    let fixture = repository();
    let reports = compute_many(&args(fixture.path(), &["src/second.ts"])).unwrap();
    let batch = batch_report(reports);
    let text = |format| {
        let mut output = Vec::new();
        render(&batch, format, &mut output).unwrap();
        String::from_utf8(output).unwrap()
    };
    let human = text(crate::cli::Format::Human);
    assert!(human.contains(
        "  ignored  ./generated.mts -> src/generated.mts (.gitignore:1: generated.mts)\n"
    ));
    let markdown = text(crate::cli::Format::Md);
    assert!(markdown.contains(
        "- ignored: `./generated.mts` → `src/generated.mts` (`.gitignore:1`: `generated.mts`)\n"
    ));
    assert_eq!(text(crate::cli::Format::Paths), "");
}

#[test]
fn a_target_outside_the_root_or_in_a_submodule_stays_unresolved() {
    let fixture = repository();
    let below = report(&fixture.path().join("src"), &["second.ts"]);
    assert_eq!(
        rows(&below["results"][0]),
        [
            "./generated.mts ignored generated.mts .gitignore:1 generated.mts",
            "../packages/pkg/lib/index.js unresolved",
        ]
    );

    git_init(&fixture.path().join("src/nested"));
    let with_submodule = report(fixture.path(), &["src/main.ts"]);
    let main = rows(&with_submodule["results"][0]);
    assert!(main.contains(&"./nested/local unresolved".to_string()));
    assert!(main.contains(&format!("./generated.mts {GENERATED}")));
}

#[test]
fn outside_a_repository_nothing_is_ignored() {
    let fixture = ignored_fixture();
    let value = report(fixture.path(), &["src/second.ts"]);
    let found = rows(&value["results"][0]);
    assert!(!found.is_empty());
    assert!(found.iter().all(|row| !row.contains(" ignored ")));
}

#[test]
fn ignored_candidates_follow_emitted_require_but_report_static_syntax() {
    let fixture = repository();
    let value = report(fixture.path(), &["src/node/reader.cts"]);
    let reader = &value["results"][0];
    assert_eq!(
        rows(reader),
        [
            "@fixture/pkg/ignored ignored packages/pkg/lib/index.js .gitignore:9 *.js",
            "@fixture/pkg/missing unresolved",
        ]
    );
    assert_eq!(reader["imports"][0]["kind"], "static");
    assert_eq!(reader["allResolve"], false);
}

#[test]
fn a_prepared_report_has_the_same_rows() {
    let fixture = repository();
    assert_prepared_matches(
        fixture.path(),
        &["src/main.ts", "src/second.ts", "src/node/reader.cts"],
    );
}

#[test]
fn import_equals_retains_require_and_types_for_external_and_ignored_targets() {
    let fixture = materialize_gitignore_fixture("opal-equals");
    git_init(fixture.path());
    git_add_all(fixture.path());
    let value = assert_prepared_matches(fixture.path(), &["reader.cts"]);
    let file = &value["results"][0];
    assert_eq!(file["allResolve"], true, "{value}");
    assert_eq!(file["unresolved"], serde_json::json!([]));
    assert_eq!(
        rows(file),
        [
            "#opal external",
            "opal ignored packages/opal/dist/opal.cjs .gitignore:1 packages/opal/dist/",
            "opal/hue ignored packages/opal/dist/hue.d.cts .gitignore:1 packages/opal/dist/",
            "#hue external",
        ]
    );
    for row in file["imports"].as_array().unwrap() {
        assert_eq!(row["kind"], "type");
    }
}

fn assert_prepared_matches(root: &Path, files: &[&str]) -> serde_json::Value {
    let paths = files.iter().map(PathBuf::from).collect::<Vec<_>>();
    let targets = resolve_targets(&paths, Some(root), None).unwrap();
    let paths = targets
        .iter()
        .map(|target| target.abs_file.clone())
        .collect::<Vec<_>>();
    let plan = TsFactPlan {
        imports: true,
        erased_imports: true,
        resources: true,
        ..TsFactPlan::default()
    };
    let facts = collect_ts_facts(&paths, plan);
    let v2_config = targets[0]
        .config(targets[0].explicit_config.as_deref())
        .unwrap();
    let prepared = batch_report_from_prepared_facts(
        &targets[0].root,
        paths,
        &facts,
        PreparedResolveCheckResolution {
            visible: targets[0].visible_files(),
            source_store: &targets[0].sources,
            explicit_tsconfig: None,
            session: &targets[0].session,
            workspace: &targets[0].session.workspace(&targets[0].root),
            generated_sources: &v2_config.generated_sources,
        },
    )
    .unwrap();
    let direct = report(root, files);
    assert_eq!(serde_json::to_value(prepared).unwrap(), direct);
    direct
}

#[test]
fn only_a_type_import_resolves_to_a_declaration() {
    let root = super::super::tests::named_fixture("resolve-check-type-declarations");
    let value = report(&root, &["types.ts", "values.ts"]);
    let resolved: Vec<&str> = value["results"][0]["imports"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["resolved"].as_str().unwrap())
        .collect();
    assert_eq!(
        resolved,
        [
            "mts-only.d.mts",
            "cts-only.d.cts",
            "ts-only.d.ts",
            "tsx-only.d.ts",
            "jsx-only.d.ts"
        ]
    );
    let found = rows(&value["results"][1]);
    assert!(!found.is_empty());
    assert!(found.iter().all(|row| row.ends_with(" unresolved")));
}

#[test]
fn a_name_that_reads_as_pathspec_magic_reaches_git_as_a_path() {
    let root = Path::new("root");
    assert_eq!(git_path(root, &root.join(":odd/x.ts")), b"./:odd/x.ts");
}

#[test]
fn root_dirs_inherited_from_base_include_ignored_types() {
    let fixture = repository();
    let value = report(fixture.path(), &["overlay/read.ts"]);
    assert_eq!(value["allResolve"], true);
    assert_eq!(
        rows(&value["results"][0]),
        ["./types ignored src/gen/types.ts .gitignore:8 gen/"]
    );
}

#[test]
fn declared_gitignored_generated_outputs_pass_on_fresh_clone_and_reject_near_misses() {
    let fixture = materialize_gitignore_fixture("generated-sources-gitignored");
    git_init(fixture.path());
    git_add_all(fixture.path());

    let value = assert_prepared_matches(
        fixture.path(),
        &[
            "src/user-service.ts",
            "src/near-misses.ts",
            "src/negated-output.ts",
            "src/value-of-dts.ts",
        ],
    );
    let by_file = |name: &str| {
        value["results"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["file"] == name)
            .unwrap()
    };

    let service = by_file("src/user-service.ts");
    assert_eq!(service["allResolve"], true, "{service}");
    assert_eq!(
        rows(service),
        [
            "./gql/graphql ignored src/gql/graphql.mts .gitignore:1 /src/gql/*",
            "./gql/existing ignored src/gql/existing.tsx .gitignore:1 /src/gql/*",
            "./dts/types ignored src/dts/types.d.ts .gitignore:3 /src/dts/",
            "@/routeTree.gen ignored src/routeTree.gen.ts .gitignore:4 src/routeTree.gen.ts",
            "@fixture/gql ignored packages/gql/src/gql/index.ts .gitignore:5 packages/gql/src/gql/",
        ]
    );

    let near = by_file("src/near-misses.ts");
    assert_eq!(near["allResolve"], false, "{near}");
    assert_eq!(
        rows(near),
        [
            "@/other/routeTree.gen unresolved",
            "./typo.js unresolved",
            "./missing unresolved",
            "target unresolved",
        ]
    );
    assert_eq!(near["imports"][3]["computed"], true);

    let negated = by_file("src/negated-output.ts");
    assert_eq!(negated["allResolve"], false, "{negated}");
    assert_eq!(
        rows(negated),
        ["./gql/tracked.ts unresolved", "./unignored/gen unresolved",]
    );

    let value_dts = by_file("src/value-of-dts.ts");
    assert_eq!(value_dts["allResolve"], false, "{value_dts}");
    assert_eq!(rows(value_dts), ["./dts/types unresolved"]);
}

#[test]
fn declared_generated_outputs_stay_unresolved_outside_a_git_repository() {
    let fixture = materialize_gitignore_fixture("generated-sources-gitignored");
    let value = report(fixture.path(), &["src/user-service.ts"]);
    let service = &value["results"][0];
    assert_eq!(service["allResolve"], false, "{service}");
    assert!(rows(service).iter().all(|row| row.ends_with(" unresolved")));
}

#[test]
fn node16_commonjs_declared_outputs_probe_require_export_branch() {
    let fixture = materialize_gitignore_fixture("generated-sources-node16-cjs");
    git_init(fixture.path());
    git_add_all(fixture.path());
    let value =
        assert_prepared_matches(fixture.path(), &["src/cjs-reader.ts", "src/esm-reader.mts"]);
    let cjs = &value["results"][0];
    let esm = &value["results"][1];
    assert_eq!(cjs["file"], "src/cjs-reader.ts");
    assert_eq!(cjs["allResolve"], true, "{cjs}");
    assert_eq!(
        rows(cjs),
        ["@fixture/dual ignored packages/dual/src/gql/cjs.cjs .gitignore:1 packages/dual/src/gql/"]
    );
    assert_eq!(esm["file"], "src/esm-reader.mts");
    assert_eq!(esm["allResolve"], true, "{esm}");
    assert_eq!(
        rows(esm),
        ["@fixture/dual ignored packages/dual/src/gql/esm.mjs .gitignore:1 packages/dual/src/gql/"]
    );
}
