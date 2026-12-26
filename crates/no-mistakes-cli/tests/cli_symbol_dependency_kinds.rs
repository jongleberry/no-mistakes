// no-mistakes-disable-file test-correspondence: CLI subprocess exercises the compiled binary
//! `dependencies` and `dependents` with `--symbols`: relationship filters, and
//! imports that are shadowed, external, dynamic or assets.
use crate::common::{fixture, run, stdout};

#[test]
fn dependencies_symbols_type_filters_star_reexported_types() {
    let root = fixture("symbol-export");
    let output = run(&[
        "dependencies",
        "star-barrel.mts#SourceShape",
        "--root",
        root.to_str().unwrap(),
        "--symbols",
        "--relationship",
        "import-type",
        "--format",
        "paths",
    ]);

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(stdout(&output), "source.mts#SourceShape\n");
}

#[test]
fn type_star_reexports_link_a_name_that_is_a_value_and_a_type() {
    let root = fixture("symbol-export");
    let links = |command: &str, symbol: &str| {
        let output = run(&[
            command,
            symbol,
            "--root",
            root.to_str().unwrap(),
            "--symbols",
            "--relationship",
            "import-type",
            "--format",
            "paths",
        ]);
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "stderr: {error}");
        stdout(&output)
    };
    for name in ["Inline", "Merged"] {
        let source = format!("type-star-merged-source.mts#{name}");
        let barrel = format!("type-star-merged-barrel.mts#{name}");
        assert_eq!(links("dependencies", &barrel), format!("{source}\n"));
        let dependents = links("dependents", &source);
        assert!(
            dependents.lines().any(|line| line == barrel),
            "{name}: {dependents}"
        );
    }
}

#[test]
fn dependencies_symbols_type_filters_exported_interfaces() {
    let root = fixture("symbol-export");
    let output = run(&[
        "dependencies",
        "interface-reference.mts#Derived",
        "--root",
        root.to_str().unwrap(),
        "--symbols",
        "--relationship",
        "import-type",
        "--format",
        "paths",
    ]);

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(stdout(&output), "source.mts#SourceShape\n");
}

#[test]
fn dependents_symbols_keep_file_fallback_for_exporting_importers() {
    let root = fixture("symbol-export");
    let output = run(&[
        "dependents",
        "source.mts#alpha",
        "--root",
        root.to_str().unwrap(),
        "--symbols",
        "--format",
        "paths",
    ]);

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(stdout(&output).contains("exporting-top-level-consumer.mts\n"));
}

#[test]
fn dependencies_symbols_ignores_shadowed_import_references() {
    let root = fixture("symbol-export");
    let output = run(&[
        "dependencies",
        "shadowed-import.mts#run",
        "--root",
        root.to_str().unwrap(),
        "--symbols",
        "--format",
        "paths",
    ]);

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(stdout(&output), "");
}

#[test]
fn dependencies_symbols_can_target_external_module_imports() {
    let root = fixture("symbol-export");
    let output = run(&[
        "dependencies",
        "external-schema.mts#schema",
        "--root",
        root.to_str().unwrap(),
        "--symbols",
        "--target-module",
        "zod",
        "--format",
        "paths",
    ]);

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(stdout(&output), "zod\n");
}

#[test]
fn dependencies_symbols_include_scoped_dynamic_imports() {
    let root = fixture("symbol-export");
    let output = run(&[
        "dependencies",
        "dynamic-loader.mts#load",
        "--root",
        root.to_str().unwrap(),
        "--symbols",
        "--relationship",
        "import-dynamic",
        "--format",
        "paths",
    ]);

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(stdout(&output).contains("dynamic-chunk.mts\n"));
}

#[test]
fn dependencies_symbols_include_asset_imports_as_files() {
    let root = fixture("symbol-export");
    let output = run(&[
        "dependencies",
        "asset-consumer.mts#get",
        "--root",
        root.to_str().unwrap(),
        "--symbols",
        "--relationship",
        "asset",
        "--format",
        "paths",
    ]);

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(stdout(&output), "data.json\n");
}

#[test]
fn a_glob_that_takes_one_name_from_a_barrel_depends_on_no_other() {
    let root = fixture("queries-glob");
    let dependents = |symbol: &str| {
        let output = run(&[
            "--lock-timeout",
            "0",
            "dependents",
            symbol,
            "--root",
            root.to_str().unwrap(),
            "--format",
            "paths",
        ]);
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "stderr: {error}");
        stdout(&output)
    };
    assert_eq!(
        dependents("barrel/orders/format.ts#formatOrder"),
        "barrel/orders/index.ts\n"
    );
    assert_eq!(
        dependents("barrel/orders/routes.ts#routes"),
        "barrel/loader.ts\nbarrel/orders/index.ts\n"
    );
}
