use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Command;

fn rust_use(subcommand: &str, file: &str) -> BTreeSet<String> {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/rust-name-resolution"),
    );
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([subcommand, "--relationship", "rust", "--depth", "1"])
        .args(["--format", "json", "--root"])
        .args([root.as_os_str(), format!("crates/{file}").as_ref()])
        .output()
        .expect("no-mistakes should run");
    assert!(output.status.success(), "{output:?}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("JSON report");
    let files = report["files"].as_array().expect("files").iter();
    files
        .filter(|file| {
            let via = file["via"].as_array().expect("via");
            via.iter().any(|kind| kind == "rust-use")
        })
        .map(|file| {
            let path = file["path"].as_str().expect("path").replace('\\', "/");
            path.trim_start_matches("crates/").to_owned()
        })
        .collect()
}

fn assert_uses(file: &str, expected: &[&str]) {
    let expected: BTreeSet<_> = expected.iter().map(|path| (*path).to_owned()).collect();
    assert_eq!(rust_use("dependencies", file), expected, "{file}");
}

const CATALOG: &str = "shop/src/catalog.rs";
const ITEM: &str = "shop/src/catalog/item.rs";
const PRICES: &str = "shop/src/catalog/prices.rs";
const STOCK: &str = "shop/src/stock_level.rs";
const SHADOWED: &str = "shop/src/shadowed.rs";
const LIMITS: &str = "shop/src/limits.rs";
const LABELS: &str = "shop/src/labels.rs";
const WORDING: &str = "shop/src/wording.rs";
const STAMPS: &str = "shop/src/stamps.rs";

#[test]
fn re_exports_lead_to_the_declaring_file() {
    assert_uses("shop/src/checkout.rs", &[CATALOG, ITEM, PRICES, STOCK]);
    assert_uses(
        "shop/src/cart/lines.rs",
        &["shop/src/cart.rs", CATALOG, ITEM],
    );
    assert_uses(
        "shop/src/receipt.rs",
        &[
            "shop/src/currency.rs",
            "money/src/lib.rs",
            "money/src/amount.rs",
            "money/src/format.rs",
            "money/src/rounding.rs",
        ],
    );
}

#[test]
fn conditional_modules_lead_to_every_declaring_file() {
    assert_uses(
        "shop/src/discounts.rs",
        &[
            "shop/src/platform.rs",
            "shop/src/platform_other.rs",
            "shop/src/platform_unix.rs",
        ],
    );
}

#[test]
fn unqualified_names_follow_the_glob_that_imports_them() {
    assert_uses(
        "shop/src/checkout/tests.rs",
        &["shop/src/checkout.rs", CATALOG, PRICES, STOCK],
    );
    assert_uses("shop/src/shadowed/inherited.rs", &[SHADOWED, LIMITS]);
}

#[test]
fn local_and_private_names_do_not_follow_a_glob() {
    for child in ["variables", "items", "explicit"] {
        assert_uses(&format!("shop/src/shadowed/{child}.rs"), &[SHADOWED]);
    }
    assert_uses("shop/src/private_names.rs", &[CATALOG]);
}

#[test]
fn a_condition_calls_the_function_that_its_variable_is_named_after() {
    for child in [
        "if_let",
        "else_branch",
        "while_let",
        "chain",
        "matched_value",
        "matches_pattern",
    ] {
        let file = format!("shop/src/shadowed/conditions/{child}.rs");
        assert_uses(&file, &[SHADOWED, LIMITS]);
    }
    assert_uses("shop/src/shadowed/conditions/bound.rs", &[SHADOWED]);
}

#[test]
fn a_macro_call_leads_only_to_a_macro() {
    for (child, targets) in [
        ("standard_macros", &[LABELS][..]),
        ("local_macro", &[LABELS]),
        ("macro_call", &[LABELS, STAMPS]),
        ("qualified", &[LABELS, STAMPS]),
        ("proc_macro", &[LABELS, "marks/src/lib.rs"]),
        ("imported_function", &[LABELS, STAMPS, WORDING]),
    ] {
        assert_uses(&format!("shop/src/labels/{child}.rs"), targets);
    }
}

#[test]
fn a_function_call_never_leads_to_a_macro() {
    for (child, targets) in [
        ("function", &[LABELS, WORDING][..]),
        ("function_beside_macro", &[LABELS, WORDING]),
        ("block_macro", &[LABELS, WORDING]),
        ("imported_macro", &[LABELS, STAMPS, WORDING]),
    ] {
        assert_uses(&format!("shop/src/labels/{child}.rs"), targets);
    }
}

#[test]
fn every_glob_that_leads_to_a_name_is_linked() {
    assert_uses(
        "shop/src/till/open.rs",
        &[
            "shop/src/till.rs",
            "shop/src/till/card.rs",
            "shop/src/till/cash.rs",
            "money/src/lib.rs",
            "money/src/rounding.rs",
        ],
    );
}

#[test]
fn included_fragments_share_the_names_of_their_module() {
    let registry = "shop/src/registry.rs";
    assert_uses("shop/src/registry_entries.rs", &[registry, CATALOG, ITEM]);
    assert_uses(
        "shop/src/registry_lookup.rs",
        &[registry, "shop/src/registry_entries.rs", CATALOG, ITEM],
    );
}

#[test]
fn unresolved_names_keep_only_the_edges_of_their_written_path() {
    // `price_of` and `Item` match by name in the reference index.
    assert_uses("shop/src/unresolved.rs", &[CATALOG, ITEM, PRICES]);
}

#[test]
fn a_crate_outside_the_configuration_adds_no_edge() {
    assert_uses("shop/src/unconfigured.rs", &[]);
}

#[test]
fn modules_that_import_each_other_resolve_both_ways() {
    let (left, right) = ("shop/src/mutual/left.rs", "shop/src/mutual/right.rs");
    assert_uses(left, &["shop/src/mutual.rs", right]);
    assert_uses(right, &["shop/src/mutual.rs", left]);
}

#[test]
fn block_imports_and_fragments_stay_in_their_function() {
    assert_uses("shop/src/scoped/by_block.rs", &[CATALOG, PRICES]);
    assert_uses("shop/src/scoped/fragment.rs", &[]);
}

#[test]
fn restricted_re_exports_reach_the_modules_that_can_see_them() {
    assert_uses(
        "shop/src/scoped/outer/sibling.rs",
        &[
            "shop/src/scoped.rs",
            "shop/src/scoped/outer.rs",
            "shop/src/scoped/outer/tools.rs",
            "shop/src/scoped/outer/vault.rs",
            "shop/src/scoped/outer/vault/keys.rs",
        ],
    );
}

#[test]
fn foreign_functions_are_declared_by_their_extern_block() {
    let native = ["shop/src/native.rs", "shop/src/native/bindings.rs"];
    assert_uses("shop/src/printer.rs", &native);
}

#[test]
fn a_bare_name_in_a_pattern_keeps_only_the_written_import() {
    assert_uses("shop/src/scoped/patterns.rs", &[LIMITS]);
}

#[test]
fn a_bare_variant_keeps_only_the_written_import() {
    assert_uses("shop/src/tones/paint.rs", &["shop/src/tones.rs"]);
}

#[test]
fn exported_macros_are_found_at_the_crate_root() {
    assert_uses(
        "shop/tests/checkout.rs",
        &["shop/src/lib.rs", CATALOG, ITEM],
    );
}

#[test]
fn dependents_include_callers_behind_two_crates_of_re_exports() {
    let callers = rust_use("dependents", "money/src/amount.rs");
    let expected = [
        "money/src/lib.rs",
        "shop/src/currency.rs",
        "shop/src/receipt.rs",
    ];
    assert_eq!(callers, expected.map(str::to_owned).into());
}

#[test]
fn rust_symbol_owners() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/rust-symbol-owners");
    let mut results = serde_json::Map::new();
    for name in [
        "read",
        "parse",
        "Parser::parse",
        "open",
        "Reader::open",
        "emit",
        "Printer::emit",
        "flush",
        "unique",
    ] {
        let query = |args: &[&str]| {
            let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
                .args(args)
                .args(["--format", "json", "--root"])
                .arg(&root)
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
        };
        let impact = query(&[
            "symbols",
            "src/parser.rs",
            "--mode",
            "signature-impact",
            "--symbol",
            name,
        ]);
        let calls = query(&["call-sites", "src/parser.rs", name]);
        assert_eq!(impact["candidates"], calls["candidates"], "{name}");
        assert_eq!(impact["ambiguous"], calls["ambiguous"]);
        results.insert(name.to_owned(), serde_json::json!([impact, calls]));
    }
    insta::assert_snapshot!(
        "rust_symbol_owners",
        serde_json::to_string_pretty(&results).unwrap()
    );
}

#[test]
fn rust_symbol_owner_text_and_unknown_owner() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/rust-symbol-owners");
    for args in [
        &[
            "symbols",
            "src/parser.rs",
            "--mode",
            "signature-impact",
            "--symbol",
        ][..],
        &["call-sites", "src/parser.rs"][..],
    ] {
        for format in ["human", "md"] {
            let run = |name: &str| {
                Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
                    .args(args)
                    .args([name, "--format", format, "--root"])
                    .arg(&root)
                    .output()
                    .unwrap()
            };
            let output = run("read");
            assert!(output.status.success(), "{output:?}");
            let text = String::from_utf8(output.stdout).unwrap();
            assert!(text.contains("Ambiguous Rust name"));
            assert!(text.contains("Reader::read"));
            assert_eq!(text.matches("(uncertain)").count(), 2);
            assert!(!run("Unknown::read").status.success());
        }
    }
}

fn receiver_candidates(symbol: &str) -> serde_json::Value {
    fixture_candidates("rust-receiver-scopes", "src/lib.rs", symbol)
}
fn fixture_candidates(fixture: &str, file: &str, symbol: &str) -> serde_json::Value {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(fixture);
    let query = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(args)
            .args([symbol, "--format", "json", "--root"])
            .arg(&root)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        report["candidates"].clone()
    };
    let calls = query(&["call-sites", file]);
    assert_eq!(
        calls,
        query(&["symbols", file, "--mode", "signature-impact", "--symbol"])
    );
    calls
}

fn assert_receiver_lines(
    candidate: &serde_json::Value,
    symbol: &str,
    certain: &[u64],
    uncertain: &[u64],
) {
    assert_eq!(candidate["symbol"], symbol);
    let mut known = Vec::new();
    let mut possible = Vec::new();
    for reference in candidate["references"].as_array().unwrap() {
        assert_eq!(reference["file"], "src/client.rs");
        let line = reference["line"].as_u64().unwrap();
        if reference["uncertain"].as_bool().unwrap() {
            possible.push(line);
        } else {
            known.push(line);
        }
    }
    assert_eq!(known, certain, "{symbol}");
    assert_eq!(possible, uncertain, "{symbol}");
}

#[test]
fn rust_symbol_owner_foreign_receivers_remain_uncertain() {
    let items = receiver_candidates("parse");
    assert_receiver_lines(&items[0], "parse", &[7], &[]);
    assert_receiver_lines(&items[1], "Parser::parse", &[4], &[5, 6]);
    assert_eq!(receiver_candidates("Parser::parse")[0], items[1]);
}

#[test]
fn rust_symbol_owner_patterns_shadow_only_in_their_scope() {
    let items = receiver_candidates("read");
    let shadowed = &[
        18, 20, // closure and for
        25, 29, // match guard and body
        34, 39, // if let and while let
        43, 47, 51, 53, 59, // tuple, struct, slice, closure and function patterns
        64, 70, 74, 78, 85, // or-pattern, loop body, let chain and let-else
    ];
    // The next arm, else, iterator expression and let-else failure see the outer Parser.
    assert_receiver_lines(
        &items[0],
        "Parser::read",
        &[15, 31, 36, 55, 67, 80, 82],
        shadowed,
    );
    assert_receiver_lines(&items[1], "Reader::read", &[16], shadowed);
    for (index, owner) in ["Parser::read", "Reader::read"].iter().enumerate() {
        assert_eq!(receiver_candidates(owner)[0], items[index]);
    }
}

#[test]
fn rust_symbol_owner_requires_resolved_paths_for_certainty() {
    let query = |name| fixture_candidates("rust-owner-paths", "src/local.rs", name);
    let read = query("read");
    assert_receiver_lines(
        &read[0],
        "Reader::read",
        &[8, 37, 57, 58, 60],
        &[6, 7, 10, 12, 13, 25, 31],
    );
    assert_eq!(query("Reader::read")[0], read[0]);
    let open = query("open");
    assert_receiver_lines(
        &open[0],
        "Reader::open",
        &[16, 17, 24, 38],
        &[14, 15, 32, 55],
    );
    assert_eq!(query("Reader::open")[0], open[0]);
    let emit = query("emit");
    assert_receiver_lines(&emit[0], "Print::emit", &[47, 53], &[43, 54]);
    assert_eq!(query("Print::emit")[0], emit[0]);
    // A same-named foreign trait remains uncertain for both impl members.
    let output = query("Output");
    assert_receiver_lines(&output[0], "Print::Output", &[48, 51], &[44, 50]);
    assert_eq!(query("Print::Output")[0], output[0]);
    let mut parse = query("parse");
    let reexport = parse[1]["references"]
        .as_array_mut()
        .unwrap()
        .pop()
        .unwrap();
    assert_eq!(
        reexport,
        serde_json::json!({"file":"src/lib.rs","line":5,"uncertain":false})
    );
    assert_receiver_lines(&parse[1], "parse", &[19, 20], &[18, 21]);
}

#[test]
fn rust_symbol_owner_bindings_and_reexports() {
    let query = |name| fixture_candidates("rust-binding-paths", "src/parser.rs", name);
    let mut parse = query("parse");
    assert_receiver_lines(&parse[0], "Parser::parse", &[], &[60, 65]);
    let refs = parse[1]["references"].as_array_mut().unwrap();
    assert_eq!(
        refs.remove(0),
        serde_json::json!({"file":"src/barrel.rs","line":1,"uncertain":false})
    );
    assert_receiver_lines(
        &parse[1],
        "parse",
        &[1, 2, 5, 26, 27, 46, 47],
        &[7, 9, 12, 15, 17, 21, 24, 35, 39, 42, 43, 51],
    );
    let paint = query("paint");
    assert_eq!(
        paint[0]["references"],
        serde_json::json!([{"file":"src/screen.rs","line":4,"uncertain":false}])
    );
    assert_eq!(query("Printer::paint"), paint);
}

#[test]
fn rust_symbol_owner_generic_shadow_and_mixed_lines() {
    let query = |name| fixture_candidates("rust-binding-paths", "src/parser.rs", name);
    let read = query("read");
    assert_receiver_lines(&read[0], "Parser::read", &[54, 55], &[30, 31, 56]);
    assert_receiver_lines(&read[1], "Reader::read", &[], &[30, 31, 54, 55, 56]);
    assert_eq!(query("Parser::read")[0], read[0]);
}

#[test]
fn rust_reference_owners_keep_each_possible_use() {
    let query = |name| fixture_candidates("rust-reference-owners", "src/core_api.rs", name);
    let mut tick = query("tick");
    let mut mode = query("Mode");
    assert_eq!(query("Signal::tick")[0], tick[1]);
    assert_eq!(query("Dial::tick")[0], tick[0]);
    assert_eq!(query("Signal::Mode")[0], mode[0]);

    // The conditional alias has two possible origins. A separate free call
    // in lamp.rs must not suppress either implementation member.
    for (candidate, line, uncertain) in [(&mut tick[1], 3, true), (&mut mode[0], 4, true)] {
        assert_eq!(
            candidate["references"]
                .as_array_mut()
                .unwrap()
                .pop()
                .unwrap(),
            serde_json::json!({"file":"src/lamp.rs","line":line,"uncertain":uncertain})
        );
    }
    assert_eq!(
        tick[2]["references"].as_array_mut().unwrap().pop().unwrap(),
        serde_json::json!({"file":"src/lamp.rs","line":6,"uncertain":false})
    );
    assert_receiver_lines(&tick[0], "Dial::tick", &[12], &[10, 11, 16]);
    assert_receiver_lines(&tick[1], "Signal::tick", &[4, 13], &[10, 11, 16]);
    assert_receiver_lines(&tick[2], "tick", &[1, 9], &[]);
    assert_receiver_lines(&mode[0], "Signal::Mode", &[5], &[18]);
    assert_receiver_lines(&mode[1], "Mode", &[], &[]);

    // Both files are scanned for Signal above. Only Gong owns these implementations.
    let gong = fixture_candidates("rust-reference-owners", "src/lib.rs", "Gong::tick");
    let references = gong[0]["references"].as_array().unwrap();
    for (file, line) in [("src/bells.rs", 5), ("src/core_api.rs", 14)] {
        let implementation = serde_json::json!({"file":file,"line":line,"uncertain":false});
        assert!(references.contains(&implementation));
    }
}
