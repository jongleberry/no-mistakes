use super::*;
use serde_json::json;
use std::path::PathBuf;

#[test]
fn apply_own_rejects_invalid_compiler_and_list_shapes() {
    let root = PathBuf::from("/repo");
    let path = root.join("tsconfig.json");
    let mut config = EffectiveConfig::new(path.clone(), root.clone());
    let ok = |value: &str| Ok(root.join(value));

    let cases = [
        (
            json!({ "compilerOptions": { "moduleResolution": false } }),
            "moduleResolution",
        ),
        (json!({ "compilerOptions": { "baseUrl": 1 } }), "baseUrl"),
        (json!({ "compilerOptions": { "outDir": false } }), "outDir"),
        (json!({ "compilerOptions": { "paths": [] } }), "paths"),
        (
            json!({ "compilerOptions": { "paths": { "@lib/*": "src" } } }),
            "paths",
        ),
        (json!({ "files": "src/entry.ts" }), "files"),
        (json!({ "files": [1] }), "files"),
        (json!({ "include": "src/**" }), "include"),
        (json!({ "exclude": false }), "exclude"),
        (json!({ "references": { "path": "pkg" } }), "references"),
        (json!({ "references": [1] }), "references"),
        (json!({ "references": [{}] }), "references"),
    ];
    for (value, expected) in cases {
        let err = config
            .apply_own(&value, &path, &root, &ok)
            .expect_err("invalid config should fail");
        assert!(
            err.to_ascii_lowercase()
                .contains(&expected.to_ascii_lowercase()),
            "{expected}: {err}"
        );
    }

    let err = config
        .apply_own(&json!({ "references": ["pkg"] }), &path, &root, &|_| {
            Err("missing project reference".to_string())
        })
        .expect_err("unresolved project references should fail");
    assert!(err.contains("missing project reference"));

    config
        .apply_own(
            &json!({
                "compilerOptions": {
                    "paths": { "@lib/*": ["src/*"] }
                },
                "include": ["src/**"],
                "exclude": ["dist"],
                "references": [{ "path": "pkg" }, "other"]
            }),
            &path,
            &root,
            &|value| Ok(root.join(value)),
        )
        .expect("valid include, exclude, paths, and references should apply");
    assert!(config.includes.is_some());
    assert!(config.excludes.is_some());
    assert!(config.paths.is_some());
    assert_eq!(config.references.len(), 2);

    let mut files_config = EffectiveConfig::new(path.clone(), root.clone());
    files_config
        .apply_own(
            &json!({ "files": ["src/entry.ts"] }),
            &path,
            &root,
            &|value| Ok(root.join(value)),
        )
        .expect("files-only configs should apply without compilerOptions");
    assert!(files_config.files.is_some());
}

#[test]
fn apply_own_clears_inherited_custom_conditions_with_null_or_malformed_values() {
    let root = PathBuf::from("/repo");
    let path = root.join("tsconfig.json");
    let ok = |value: &str| Ok(root.join(value));

    for value in [
        json!(null),
        json!([]),
        json!("bun"),
        json!(["bun", 1]),
        json!([1]),
        json!({ "bun": true }),
    ] {
        let mut base = EffectiveConfig::new(root.join("tsconfig.base.json"), root.clone());
        base.apply_own(
            &json!({ "compilerOptions": { "customConditions": ["bun"] } }),
            &root.join("tsconfig.base.json"),
            &root,
            &ok,
        )
        .unwrap();

        let mut child = EffectiveConfig::new(path.clone(), root.clone());
        child.inherit(base);
        assert_eq!(
            child.custom_conditions.as_deref(),
            Some(&["bun".to_string()][..])
        );
        child
            .apply_own(
                &json!({
                    "compilerOptions": {
                        "customConditions": value,
                        "paths": { "@lib/*": ["src/*"] }
                    }
                }),
                &path,
                &root,
                &ok,
            )
            .expect("null or malformed customConditions should count as unset");
        assert_eq!(child.custom_conditions.as_deref(), Some(&[][..]));
        assert!(child.paths.is_some());
    }
}
