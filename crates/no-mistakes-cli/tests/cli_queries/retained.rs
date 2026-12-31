#[test]
fn retained_exports_count_only_other_files() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/retained-exports");
    type Case<'a> = (&'a str, &'a str, &'a str, Option<&'a str>, usize, bool);
    let cases: Vec<Case<'_>> = serde_json::from_str(include_str!(
        "../../../../fixtures/retained-exports/cases.json"
    ))
    .unwrap();
    for (project, file, name, reason, count, uncertain) in cases {
        let root = base.join(project);
        let output = run(&[
            "dead-exports",
            file,
            name,
            "--root",
            root.to_str().unwrap(),
            "--json",
        ]);
        let dead = reason.is_none() && !uncertain;
        let status = output.status.code();
        assert_eq!(status, Some(i32::from(dead)), "{file} {name}: {output:?}");
        let report = json(&output);
        let row = &report["results"][0];
        assert_eq!(report["anyDead"], dead);
        assert_eq!(row["reason"].as_str(), reason);
        assert_eq!(row["uncertain"].as_bool().unwrap_or(false), uncertain);
        assert_eq!(row["referenced"], count > 0);
        assert_eq!(row["importerCount"], count);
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
