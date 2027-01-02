use super::symbols_json;
use crate::cli::Format;
use crate::codebase::queries::call_sites::{run_json as call_json, CallSitesArgs};
use crate::codebase::queries::dead_exports::{run_json as dead_json, DeadExportsArgs};
use crate::codebase::symbols::{ExportKindArg, Include, SymbolsArgs, SymbolsMode};
use serde_json::Value;
use std::path::{Path, PathBuf};

mod csharp_receiver_gaps;
mod csharp_receiver_review;
mod csharp_receiver_shapes;
mod errors_and_prepared;
mod extensions;
mod native_receivers;
mod python;
mod receiver_queries;
mod rust;
mod swift_dotnet;

fn root() -> PathBuf {
    let raw = no_mistakes_invocation::RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/lang-frontends/non-ts-symbols",
    );
    raw.canonicalize().unwrap_or(raw)
}

fn malformed_root() -> PathBuf {
    no_mistakes_invocation::RepoPath::resolve_os_path(&root(), "rustpkg_malformed")
}

fn symbol_args(root: &Path, file: &str) -> SymbolsArgs {
    SymbolsArgs {
        files: vec![PathBuf::from(file)],
        root: Some(root.to_path_buf()),
        tsconfig: None,
        config: None,
        mode: SymbolsMode::List,
        symbol: None,
        kinds: Vec::new(),
        include: Include::Exports,
        format: Some(Format::Json),
        json: true,
        timings: false,
    }
}

fn symbols_val(root: &Path, file: &str, kinds: Vec<ExportKindArg>) -> Value {
    let mut args = symbol_args(root, file);
    args.kinds = kinds;
    serde_json::from_str(&symbols_json(&args).unwrap().expect("lang symbols")).unwrap()
}

fn impact_val(root: &Path, file: &str, symbol: &str) -> Value {
    let mut args = symbol_args(root, file);
    args.mode = SymbolsMode::SignatureImpact;
    args.symbol = Some(symbol.to_string());
    serde_json::from_str(&symbols_json(&args).unwrap().expect("lang impact")).unwrap()
}

fn dead_val(root: &Path, file: &str, names: &[&str]) -> Value {
    serde_json::from_str(
        &dead_json(DeadExportsArgs {
            file: PathBuf::from(file),
            names: names.iter().map(|n| (*n).to_string()).collect(),
            root: Some(root.to_path_buf()),
            tsconfig: None,
            format: Some(Format::Json),
            json: true,
        })
        .unwrap(),
    )
    .unwrap()
}

fn call_val(root: &Path, file: &str, name: &str) -> Value {
    serde_json::from_str(
        &call_json(CallSitesArgs {
            file: PathBuf::from(file),
            export_name: name.to_string(),
            root: Some(root.to_path_buf()),
            tsconfig: None,
            format: Some(Format::Json),
            json: true,
        })
        .unwrap(),
    )
    .unwrap()
}

fn export_kind<'a>(report: &'a Value, name: &str) -> &'a str {
    report["files"][0]["exports"]
        .as_array()
        .expect("exports")
        .iter()
        .find(|row| row["name"] == name)
        .unwrap_or_else(|| panic!("missing export {name} in {report}"))["kind"]
        .as_str()
        .expect("kind")
}

fn export_names(report: &Value) -> Vec<&str> {
    report["files"][0]["exports"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|row| row["name"].as_str().expect("name"))
                .collect()
        })
        .unwrap_or_default()
}

fn dead_row<'a>(report: &'a Value, name: &str) -> &'a Value {
    report["results"]
        .as_array()
        .expect("results")
        .iter()
        .find(|row| row["name"] == name)
        .unwrap_or_else(|| panic!("missing dead row {name} in {report}"))
}

fn caller_files(list: &Value) -> Vec<&str> {
    list.as_array()
        .expect("array")
        .iter()
        .map(|row| row["file"].as_str().expect("file"))
        .collect()
}

#[test]
fn go_qualified_type_call_sites() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/symbols/go-qualified-type",
    );
    let report = call_val(&root, "cart.go", "T");
    assert_eq!(
        caller_files(&report["callSites"]),
        ["use_test.go"],
        "{report}"
    );
}

#[test]
fn rust_parent_glob_uses_the_recorded_import_line() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/symbols/rust-import",
    );
    let mut args = symbol_args(&root, "src/outer/child.rs");
    args.files.push(PathBuf::from("src/outer/control.rs"));
    args.include = Include::Imports;
    let report: Value = serde_json::from_str(&symbols_json(&args).unwrap().unwrap()).unwrap();
    let files = report["files"].as_array().unwrap();
    assert_eq!(files.len(), 2);
    for (file, line) in files.iter().zip([2, 1]) {
        let imports = file["imports"].as_array().expect("recorded Rust import");
        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0]["source"], "outer");
        assert_eq!(imports[0]["line"], line);
    }
}

#[test]
fn jvm_sibling_types_call_sites() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/symbols/jvm-sibling-types",
    );
    for (file, name, caller) in [
        ("Seed.java", "Seed", "Bed.java"),
        ("Bud.kt", "Bud", "Stem.kt"),
    ] {
        let report = call_val(&root, file, name);
        assert_eq!(caller_files(&report["callSites"]), [caller], "{report}");
    }
}

#[test]
fn jvm_cross_language_siblings() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/symbols/jvm-cross-language-siblings",
    );
    for (file, name, caller) in [
        ("Seed.java", "Seed", "Stem.kt"),
        ("Stem.kt", "Stem", "Bed.java"),
    ] {
        let calls = call_val(&root, file, name);
        assert_eq!(caller_files(&calls["callSites"]), [caller], "{calls}");
        let report = dead_val(&root, file, &[name]);
        let row = dead_row(&report, name);
        assert_eq!(row["referenced"], true);
        assert_eq!(row["importerCount"], 1);
        assert_eq!(report["anyDead"], false);
    }
}
