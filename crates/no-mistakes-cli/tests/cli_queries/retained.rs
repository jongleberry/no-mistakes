use crate::common::parallel::worker_pool;
use no_mistakes::codebase::queries::DeadExportsArgs;
use rayon::prelude::*;

#[test]
fn retained_exports_count_only_other_files() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/retained-exports");
    type Case<'a> = (&'a str, &'a str, &'a str, Option<&'a str>, usize, bool);
    let cases: Vec<Case<'_>> = serde_json::from_str(include_str!(
        "../../../../fixtures/retained-exports/cases.json"
    ))
    .unwrap();
    let reports = worker_pool().install(|| {
        cases
            .par_iter()
            .map(|(project, file, name, _, _, _)| {
                let root = base.join(project);
                let args = DeadExportsArgs {
                    file: PathBuf::from(file),
                    names: vec![(*name).to_string()],
                    root: Some(root),
                    tsconfig: None,
                    format: None,
                    json: true,
                };
                let text = no_mistakes::codebase::queries::dead_exports::run_json(args)
                    .unwrap_or_else(|error| {
                        panic!("{project} {file} {name}: dead-exports failed: {error:#}")
                    });
                serde_json::from_str::<serde_json::Value>(&text)
                    .unwrap_or_else(|error| panic!("{project} {file} {name}: dead-exports JSON: {error}"))
            })
            .collect::<Vec<_>>()
    });
    for ((project, file, name, reason, count, uncertain), report) in cases.iter().zip(reports) {
        let dead = reason.is_none() && !uncertain;
        let row = &report["results"][0];
        assert_eq!(
            report["anyDead"],
            dead,
            "{project} {file} {name}: {report}"
        );
        assert_eq!(
            row["reason"].as_str(),
            *reason,
            "{project} {file} {name}: {report}"
        );
        assert_eq!(
            row["uncertain"].as_bool().unwrap_or(false),
            *uncertain,
            "{project} {file} {name}: {report}"
        );
        assert_eq!(
            row["referenced"],
            *count > 0,
            "{project} {file} {name}: {report}"
        );
        assert_eq!(
            row["importerCount"], *count,
            "{project} {file} {name}: {report}"
        );
    }
}

#[test]
fn dead_exports_exit_status_matches_any_dead() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/retained-exports");
    for (project, file, name, dead) in [
        ("next-nested", "other/app/page.tsx", "Home", true),
        ("next-nested", "site/app/page.tsx", "Home", false),
    ] {
        let root = base.join(project);
        let output = run(&[
            "dead-exports",
            file,
            name,
            "--root",
            root.to_str().unwrap(),
            "--json",
        ]);
        assert_eq!(
            output.status.code(),
            Some(i32::from(dead)),
            "{project} {file} {name}: {output:?}"
        );
        assert_eq!(json(&output)["anyDead"], dead, "{project} {file} {name}");
    }
    for (project, file, dead) in [
        ("depcruise-tools", "rules.cjs", false),
        ("depcruise-tools", "unused.cjs", true),
    ] {
        let root = base.join(project);
        let output = run(&[
            "dead-exports",
            file,
            "--root",
            root.to_str().unwrap(),
            "--json",
        ]);
        assert_eq!(
            output.status.code(),
            Some(i32::from(dead)),
            "{project} {file}: {output:?}"
        );
        assert_eq!(json(&output)["anyDead"], dead, "{project} {file}");
    }
}

#[test]
fn retained_exports_keep_angular_and_wxt_evidence() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/retained-exports/overlap");
    let query = |format| {
        run(&[
            "dead-exports",
            "entrypoints/background.ts",
            "--root",
            root.to_str().unwrap(),
            "--format",
            format,
        ])
    };
    let output = query("json");
    assert!(output.status.success(), "{output:?}");
    let report = json(&output);
    let row = &report["results"][0];
    assert_eq!(row["reason"], "angular-server");
    assert_eq!(
        row["additionalReasons"],
        serde_json::json!(["wxt-background"])
    );
    assert_eq!(row["uncertain"], true);
    assert_eq!(row["importerCount"], 0);
    assert!(
        stdout(&query("human")).contains("uncertain (angular-server, wxt-background, 0 importers)")
    );
}
