//! CLI and Node share the direct importer expectations in `importers.json`.
use crate::common::{fixture, run, stdout};
use serde_json::Value;
type Files = std::collections::BTreeSet<String>;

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
    let reads_price = [
        "src/barrel/use-namespace-behind-star.ts",
        "src/barrel/use-namespace-nested.ts",
        "src/barrel/use-namespace.ts",
        "src/static/named-beside-namespace.ts",
        "tests/barrel-namespace-passed-on.test.ts",
        "tests/barrel-namespace.test.ts",
        "tests/nested-namespace.test.ts",
    ];
    for (symbol, importers) in expected() {
        let mut broader = set(&["src/barrel/use-namespace-other.ts", "src/types/star.ts"]);
        if symbol != "src/price.ts#price" {
            broader.extend(set(&reads_price));
        }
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

/// `flow` shows what calls or references a symbol. An edge that only says a load
/// may read the symbol is not in `flow.json` and must not show up here.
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
        let mut reached: Files = dependents(&symbol, &["--filter", "tests/**"]);
        if symbol != "src/price.ts#price" {
            // `dependents` keeps every importer of `export * as ns`; these read `price`.
            for name in [
                "barrel-namespace-passed-on",
                "barrel-namespace",
                "namespace-of-barrel",
                "nested-namespace",
                "use-namespace-behind-star",
                "use-namespace",
            ] {
                reached.remove(&format!("tests/{name}.test.ts"));
            }
        }
        let plan = ["plan", "--full-suite-threshold=off", "--entrypoint"];
        for command in [&plan[..], &["impact"]] {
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
            "tests/barrel-namespace-passed-on.test.ts",
            "tests/barrel-namespace.test.ts",
            "tests/barrel.test.ts",
            "tests/namespace-beside-setup.test.ts",
            "tests/namespace-member.test.ts",
            "tests/namespace-of-barrel.test.ts",
            "tests/namespace.test.ts",
            "tests/nested-namespace.test.ts",
            "tests/require-star.test.cjs",
            "tests/star.test.ts",
            "tests/then.test.ts",
            "tests/use-namespace-behind-star.test.ts",
            "tests/use-namespace-beside-named.test.ts",
            "tests/use-namespace-destructured.test.ts",
            "tests/use-namespace-in-object.test.ts",
            "tests/use-namespace-mixed.test.ts",
            "tests/use-namespace.test.ts",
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

/// A reader that takes an exported namespace by name reads the members it names,
/// and may read any export once it uses the namespace whole.
#[test]
fn tests_impact_selects_the_tests_behind_a_static_namespace() {
    let selected = |symbol: &str| {
        let report = query(&["tests", "impact", symbol, "--symbols"]);
        files(&report["selected_tests"], "test_file")
    };
    let (price, tax) = (selected("src/price.ts#price"), selected("src/price.ts#tax"));
    let cases = [
        ("barrel-namespace", true, false),
        ("barrel-namespace-passed-on", true, false),
        ("namespace-beside-setup", true, true),
        ("namespace-of-barrel", true, false),
        ("nested-namespace", true, false),
        ("use-namespace-behind-star", true, false),
        ("use-namespace-destructured", true, true),
        ("use-namespace", true, false),
        // An exact read beside a whole one must not hide it.
        ("use-namespace-beside-named", true, true),
        ("use-namespace-in-object", true, true),
        ("use-namespace-mixed", true, true),
        ("namespace-member", true, false),
        ("namespace-member-other", false, true),
    ];
    for (name, reads_price, reads_tax) in cases {
        let test = format!("tests/{name}.test.ts");
        let found = (price.contains(&test), tax.contains(&test));
        assert_eq!(found, (reads_price, reads_tax), "{name}");
    }
    assert_eq!(selected("src/setup.ts#locale"), Files::new());
    assert!(selected("src/setup.ts").contains("tests/namespace-beside-setup.test.ts"));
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

/// `taxLater` loads `price.ts` inside its body. Reading the function reads no
/// export of that module, unlike `export * as ns`.
#[test]
fn a_function_that_loads_a_module_is_not_a_namespace_of_it() {
    let read = |file: &str| -> Files {
        let report = query(&["dependencies", file, "--symbols", "--depth", "1"]);
        let rows = report["files"].as_array().unwrap().iter();
        let rows = rows.filter(|row| row["file"] == "src/price.ts");
        rows.map(|row| row["symbol"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(read("src/dynamic/use-loader.ts"), Files::new());
    assert_eq!(read("src/dynamic/loader.ts"), set(&["tax"]));
    // `export * as ns`, and a namespace that is imported and exported again.
    for file in [
        "src/dynamic/barrel-namespace.ts",
        "src/dynamic/import-equals-reexported.ts",
        "src/dynamic/namespace-reexported.ts",
    ] {
        let namespace = read(file);
        let every = set(&["price", "tax", "default"]);
        assert!(namespace.is_superset(&every), "{file}: {namespace:?}");
    }

    let selects_loader_test = |symbol: &str| {
        let report = query(&["tests", "plan", "--entrypoint", symbol, "--symbols"]);
        files(&report["selected_tests"], "test_file").contains("tests/loader.test.ts")
    };
    assert!(selects_loader_test("src/price.ts#tax"));
    assert!(!selects_loader_test("src/price.ts#price"));
}

/// Each file or function reads `src/price.ts` through an exported namespace.
#[test]
fn dependencies_list_only_the_members_read_through_an_exported_namespace() {
    let every = &["Money", "Rate", "default", "price", "tax"];
    let cases = [
        ("src/barrel/use-namespace-behind-star.ts", &["price"][..]),
        ("src/barrel/use-namespace-nested.ts", &["price"]),
        ("src/barrel/use-namespace.ts", &["price"]),
        ("src/static/named-beside-namespace.ts", &["price", "tax"]),
        ("tests/barrel-namespace-passed-on.test.ts", &["price"]),
        ("tests/barrel-namespace.test.ts", &["price"]),
        ("tests/namespace-of-barrel.test.ts", &["price"]),
        ("tests/nested-namespace.test.ts", &["price"]),
        ("src/barrel/use-namespace-destructured.ts", every),
        ("src/barrel/use-namespace-beside-named.ts#gross", every),
        ("src/barrel/use-namespace-in-object.ts#shelf", every),
        ("src/barrel/use-namespace-mixed.ts#total", every),
        ("src/barrel/use-namespace-nested-mixed.ts#ten", every),
        // `total`, in the same file, uses the namespace whole.
        ("src/barrel/use-namespace-mixed.ts#onlyTax", &["tax"]),
    ];
    for (file, symbols) in cases {
        let report = query(&["dependencies", file, "--symbols"]);
        let rows = report["files"].as_array().unwrap().iter();
        let rows = rows.filter(|row| row["file"] == "src/price.ts");
        let found: Files = rows
            .filter_map(|row| Some(row["symbol"].as_str()?.to_string()))
            .collect();
        assert_eq!(found, set(symbols), "{file}");
    }
}

/// Compound components: the name of the namespace stands in a closing tag, a
/// heritage clause, a type or an export list without being used whole.
#[test]
fn a_namespace_that_is_only_named_is_not_read_whole() {
    let every = &["Item", "Label", "Props", "Root", "gap"];
    let cases = [
        ("page.tsx", &["Item", "Root"][..]),
        ("page-nested.tsx", &["Item", "Root"]),
        ("page-whole.tsx", every),
        ("extends.ts", &["Props"]),
        ("implements.ts", &["Props"]),
        ("import-equals.ts", &["Item"]),
        ("typeof.ts", &["gap"]),
        ("typeof-indexed.ts", &["gap"]),
        ("typeof-whole.ts", every),
        // These export the namespace again; `use-passed.tsx` reads it there.
        ("passed.ts", &[]),
        ("passed-renamed.ts", &[]),
        ("passed-default.tsx#First", &["Item"]),
        ("passed-default.tsx", &["Item"]),
        ("passed-and-used.ts", every),
        ("use-passed.tsx#direct", &["Item"]),
        ("use-passed.tsx#renamed", &["Label"]),
        ("use-passed.tsx#byDefault", &["Root"]),
    ];
    for (file, symbols) in cases {
        let report = query(&["dependencies", &format!("src/menu/{file}"), "--symbols"]);
        let rows = report["files"].as_array().unwrap().iter();
        let rows = rows.filter(|row| row["file"] == "src/menu/menu.tsx");
        let found: Files = rows
            .filter_map(|row| Some(row["symbol"].as_str()?.to_string()))
            .collect();
        assert_eq!(found, set(symbols), "{file}");
    }
    let (page, passed) = ("tests/menu-page.test.tsx", "tests/menu-passed.test.tsx");
    for (symbol, tests) in [
        ("Item", &[page, passed][..]),
        ("Root", &[page]),
        // `menu-passed-other.test.ts` takes another export of `passed.ts`.
        ("Label", &[]),
    ] {
        let symbol = format!("src/menu/menu.tsx#{symbol}");
        let report = query(&["tests", "impact", &symbol, "--symbols"]);
        let selected = files(&report["selected_tests"], "test_file");
        assert_eq!(selected, set(tests), "{symbol}");
    }
}

/// The two files differ only in a comment that says `require()`.
#[test]
fn a_side_effect_import_of_a_barrel_is_a_dependent_whatever_the_comments_say() {
    for symbol in ["src/price.ts#price", "src/price.ts#tax"] {
        let found = dependents(symbol, &["--filter", "src/static/side-effect*"]);
        let barrel_loads = [
            "src/static/side-effect-barrel-comment.ts",
            "src/static/side-effect-barrel.ts",
        ];
        assert_eq!(found, set(&barrel_loads), "{symbol}");
    }
}

#[test]
fn a_glob_that_loads_the_module_is_a_dependent_of_its_symbols() {
    let found = |symbol| query_in("queries-glob", &["dependents", symbol])["files"].clone();
    let read = found("lazy/modules/report.ts#summary");
    assert_eq!(files(&read, "path"), set(&["lazy/loader.ts"]));
    assert_eq!(found("named/modules/page.ts#unused"), serde_json::json!([]));
}

/// `binding.ts` loads the symbol's own file, `barrel.ts` a chain of `export *`
/// and `named-barrel.ts` a named re-export.
#[test]
fn a_relationship_narrows_the_importers_and_not_the_barrels() {
    let args = ["--relationship", "import-dynamic", "--depth", "1"];
    let found = dependents("src/price.ts#price", &args);
    for file in ["barrel", "binding", "named-barrel"] {
        let file = format!("src/dynamic/{file}.ts");
        assert!(found.contains(&file), "{file}: {found:?}");
    }
    let left_out = [
        "src/barrel/use-namespace-star.ts",
        "src/dynamic/barrel-other.ts",
        "src/require/whole.cjs",
        "src/static/namespace-member.ts",
    ];
    for file in left_out {
        assert!(!found.contains(file), "{file}: {found:?}");
    }
}
#[path = "cli_symbol_importers/awaited.rs"]
mod awaited;
#[path = "cli_symbol_importers/python.rs"]
mod python;
#[path = "cli_symbol_importers/python_receivers.rs"]
mod python_receivers;
