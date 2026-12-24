//! One saved file per way a symbol reaches an importer, each with a twin that
//! takes another name. `importers.json` holds the direct importers of each
//! symbol; the async Node API test reads the same file.
use crate::common::{fixture, run, stdout};
use serde_json::Value;
use std::collections::BTreeSet;

type Files = BTreeSet<String>;

fn query(args: &[&str]) -> Value {
    query_in("symbol-importers", args)
}

fn query_in(name: &str, args: &[&str]) -> Value {
    let root = fixture(name);
    let mut full = vec!["--lock-timeout", "0"];
    full.extend(args);
    full.extend(["--root", root.to_str().unwrap(), "--format", "json"]);
    let output = run(&full);
    let error = String::from_utf8_lossy(&output.stderr);
    serde_json::from_str(&stdout(&output)).unwrap_or_else(|_| panic!("{args:?}: {error}"))
}

fn files(rows: &Value, key: &str) -> Files {
    let rows = rows.as_array().expect("report rows");
    rows.iter()
        .map(|row| row[key].as_str().expect("file").to_string())
        .collect()
}

fn dependents(symbol: &str, args: &[&str]) -> Files {
    let report = query(&[&["dependents", symbol], args].concat());
    files(&report["files"], "path")
}

fn expected() -> Vec<(String, Files)> {
    let path = fixture("symbol-importers").join("../importers.json");
    let json: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let symbols = json.as_object().unwrap();
    symbols
        .iter()
        .map(|(symbol, importers)| {
            let importers = importers.as_array().unwrap().iter();
            let importers = importers.map(|file| file.as_str().unwrap().to_string());
            (symbol.clone(), importers.collect())
        })
        .collect()
}

fn set(files: &[&str]) -> Files {
    files.iter().map(|file| file.to_string()).collect()
}

#[test]
fn dependents_lists_every_importer_that_may_use_the_symbol() {
    for (symbol, importers) in expected() {
        assert_eq!(
            dependents(&symbol, &["--depth", "1"]),
            importers,
            "{symbol}"
        );
    }
}

/// `export * as ns` and `export type *` count as using every symbol in
/// `dependents`; signature impact reads their members instead.
#[test]
fn signature_impact_reports_the_same_importers() {
    let broader = set(&[
        "src/barrel/use-namespace-other.ts",
        "src/barrel/use-namespace.ts",
        "src/types/star.ts",
    ]);
    for (symbol, importers) in expected() {
        let (file, name) = symbol.split_once('#').unwrap();
        let mode = ["symbols", file, "--mode", "signature-impact"];
        let report = query(&[&mode[..], &["--symbol", name]].concat());
        let mut callers = files(&report["productionCallers"], "file");
        callers.extend(files(&report["testCallers"], "file"));
        callers.extend(files(&report["exports"], "file"));
        callers.remove(file);
        let missing: Files = importers.difference(&callers).cloned().collect();
        assert!(missing.is_subset(&broader), "{symbol}: {missing:?}");
        let extra: Files = callers
            .difference(&dependents(&symbol, &[]))
            .cloned()
            .collect();
        assert_eq!(extra, Files::new(), "{symbol}");
    }
}

#[test]
fn a_package_load_has_the_same_label_in_dependents_and_signature_impact() {
    let importer = "packages/shop/src/then-sale.ts";
    let via = |rows: &Value, key: &str| {
        let row = rows.as_array().unwrap().iter();
        row.clone().find(|row| row[key] == importer).unwrap()["via"].clone()
    };
    let file = "packages/pricing/src/discount.ts";
    let symbol = format!("{file}#discount");
    let report = query(&["dependents", &symbol]);
    let mode = ["symbols", file, "--mode", "signature-impact"];
    let impact = query(&[&mode[..], &["--symbol", "discount"]].concat());
    let label = serde_json::json!(["workspace"]);
    assert_eq!(via(&report["files"], "path"), label);
    // Signature impact also names the `import` step from the package's barrel.
    let label = serde_json::json!(["import", "workspace"]);
    assert_eq!(via(&impact["productionCallers"], "file"), label);
}

/// `flow.json` holds the output from before module-read edges existed. `flow`
/// shows what calls or references a symbol, not what may read it.
#[test]
fn flow_leaves_out_loads_that_only_may_read_a_symbol() {
    let path = fixture("symbol-importers").join("../flow.json");
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for report in saved.as_array().unwrap() {
        let target = report["target"].as_str().unwrap();
        let mut found = query(&["flow", target, "--direction", "both", "--depth", "1"]);
        found.as_object_mut().unwrap().remove("root");
        assert_eq!(&found, report, "{target}");
    }
}

#[test]
fn tests_plan_and_impact_select_the_tests_behind_those_importers() {
    for (symbol, _) in expected() {
        let reached: Files = dependents(&symbol, &["--filter", "tests/**"]);
        for command in [&["plan", "--entrypoint"][..], &["impact"]] {
            let report = query(&[&["tests"], command, &[symbol.as_str(), "--symbols"]].concat());
            let selected = files(&report["selected_tests"], "test_file");
            assert!(
                selected.is_superset(&reached),
                "{symbol} {command:?}: {selected:?} should hold {reached:?}"
            );
            assert!(!selected.contains("tests/preload.test.ts"), "{symbol}");
        }
    }
    let price = dependents("src/price.ts#price", &["--filter", "tests/**"]);
    assert_eq!(
        price,
        set(&[
            "tests/barrel.test.ts",
            "tests/namespace.test.ts",
            "tests/require-star.test.cjs",
            "tests/star.test.ts",
            "tests/then.test.ts",
            "tests/whole.test.ts",
        ])
    );
}

fn exported_by(root: &str, file: &str) -> Vec<(String, Files)> {
    let report = query_in(root, &["exports-of", file]);
    let exports = report["exports"].as_array().expect("export rows");
    exports
        .iter()
        .map(|row| {
            let importers = row["importers"].as_array().unwrap().iter();
            let importers = importers.map(|file| file.as_str().unwrap().to_string());
            (
                row["name"].as_str().unwrap().to_string(),
                importers.collect(),
            )
        })
        .collect()
}

/// `expected.json` holds the direct importers of each export; the async Node
/// API test reads the same file.
#[test]
fn exports_of_and_dead_exports_count_module_loads() {
    let root = "dead-exports-dynamic-import";
    let path = fixture(root).join("../expected.json");
    let json: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for (file, exports) in json.as_object().unwrap() {
        let exports = exports.as_object().unwrap();
        let listed = exported_by(root, file);
        assert_eq!(listed.len(), exports.len(), "{file}: {listed:?}");
        for (name, importers) in listed {
            let expected: Files = serde_json::from_value(exports[&name].clone()).unwrap();
            assert_eq!(importers, expected, "{file}#{name}");
        }
        let report = query_in(root, &["dead-exports", file]);
        for row in report["results"].as_array().unwrap() {
            let name = row["name"].as_str().unwrap();
            let count = exports[name].as_array().unwrap().len();
            assert_eq!(row["importerCount"], count, "{file}#{name}");
            assert_eq!(row["referenced"], count > 0, "{file}#{name}");
        }
    }
    // A name that is no longer exported is still asked for by a destructured load.
    let removed = query_in(root, &["dead-exports", "src/price.ts", "discount"]);
    assert_eq!(removed["results"][0]["importerCount"], 1, "{removed}");
    // The only test of an export reaches it through `requireActual`.
    let report = query_in(root, &["dependents", "src/fee.ts#waiver"]);
    assert_eq!(files(&report["files"], "path"), set(&["src/fee.test.ts"]));
    // Partial mocks, Jest and Vitest: each test runs the real `parse` through
    // `convert`, so a symbol plan keeps it although `exports-of` does not list it.
    let impact = ["tests", "impact", "src/rates.ts#parse", "--symbols"];
    let report = query_in(root, &impact);
    assert_eq!(
        files(&report["selected_tests"], "test_file"),
        set(&["src/rates-jest.test.ts", "src/rates-vitest.test.ts"])
    );
}

#[test]
fn exports_of_agrees_with_dependents_on_direct_module_loads() {
    let listed = exported_by("symbol-importers", "src/ui/price-tag.tsx");
    let saved = expected();
    for (name, importers) in listed {
        // The default export's row carries its local name.
        let symbol = match name.as_str() {
            "PriceBadge" => name.clone(),
            _ => "default".to_string(),
        };
        let symbol = format!("src/ui/price-tag.tsx#{symbol}");
        let (_, direct) = saved.iter().find(|(known, _)| *known == symbol).unwrap();
        let mut direct = direct.clone();
        // `exports-of` counts a namespace import for every export of the file,
        // while `dependents` reads which members it uses.
        direct.insert("src/ui/namespace-badge.tsx".to_string());
        assert_eq!(importers, direct, "{symbol}");
    }
    let prices = exported_by("symbol-importers", "src/price.ts");
    let (_, price) = prices.iter().find(|(name, _)| name == "price").unwrap();
    for file in [
        "src/dynamic/binding.ts",
        "src/dynamic/member.ts",
        "src/dynamic/then.ts",
        "src/dynamic/whole.ts",
        "src/require/member.cjs",
        "src/require/whole.cjs",
    ] {
        assert!(price.contains(file), "{file}: {price:?}");
    }
    for file in [
        "src/dynamic/member-other.ts",
        "src/dynamic/preload.ts",
        "src/require/preload.cjs",
    ] {
        assert!(!price.contains(file), "{file}: {price:?}");
    }
}

#[test]
fn a_symbol_query_stays_within_the_requested_relationship() {
    let dynamic = dependents(
        "src/ui/price-tag.tsx#default",
        &["--relationship", "import-dynamic"],
    );
    assert_eq!(
        dynamic,
        set(&[
            "src/ui/lazy-block.tsx",
            "src/ui/lazy-retry.tsx",
            "src/ui/lazy-routes.tsx",
            "src/ui/lazy.tsx",
            "src/ui/next-dynamic.tsx",
            "src/ui/react-lazy.tsx",
        ])
    );
    let runtime = dependents(
        "src/ui/price-tag.tsx#PriceBadge",
        &["--relationship", "route-import"],
    );
    assert!(runtime.contains("src/ui/lazy-named.tsx"), "{runtime:?}");
    let types = dependents("src/price.ts#Money", &["--relationship", "import-type"]);
    assert!(types.contains("src/types/import-type.ts"), "{types:?}");
    assert!(!types.contains("src/dynamic/whole.ts"), "{types:?}");
    // `sale.ts` names the symbol in a static import; `lazy-sale.ts` loads the package.
    let package = "packages/pricing/src/discount.ts#discount";
    let direct = ["packages/pricing/src/index.ts", "packages/shop/src/sale.ts"];
    let relative = dependents(package, &["--relationship", "import"]);
    assert_eq!(relative, set(&direct));
}
