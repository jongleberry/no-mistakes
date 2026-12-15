use super::*;
use crate::module_facts::arguments::PathAnchor;
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;

#[test]
fn posix_join_interior_exclamation_is_literal_after_normalization() {
    let source = r#"import { globSync } from "node:fs";
import { join } from "node:path/posix";
globSync(join("local", "!data", "*.txt"), { cwd: "fixtures" });
globSync(join("!data", "*.txt"), { cwd: "fixtures" });
function scan(cwd: string) {
  globSync(join("local", "!data", "*.txt"), { cwd });
}
"#;
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let facts = extract_with_arguments(&parsed.program, true);
    let calls = facts.call_arguments.unwrap();
    let interior = source.find("globSync(join(\"local\"").unwrap() as u32;
    let interior = calls[&interior].path.as_ref().unwrap();
    assert_eq!(interior.segments, ["fixtures", "local", "!data", "*.txt"]);
    assert!(!interior.unsafe_node_glob_segments);
    assert!(!interior.unsafe_glob_segments);
    let leading = source.find("globSync(join(\"!data\"").unwrap() as u32;
    let leading = calls[&leading].path.as_ref().unwrap();
    assert_eq!(leading.segments, ["fixtures", "!data", "*.txt"]);
    assert!(leading.unsafe_node_glob_segments);
    assert!(leading.unsafe_glob_segments);
    let forwarded = source
        .find("globSync(join(\"local\", \"!data\", \"*.txt\"), { cwd })")
        .unwrap() as u32;
    let forwarded = calls[&forwarded].path.as_ref().unwrap();
    assert_eq!(forwarded.param, Some(0));
    assert_eq!(forwarded.segments, ["local", "!data", "*.txt"]);
    assert!(!forwarded.unsafe_node_glob_segments, "{forwarded:?}");
    assert!(!forwarded.unsafe_glob_segments, "{forwarded:?}");
}

#[test]
fn module_glob_cwd_and_arrays_keep_literal_suffix_evidence() {
    let source = r#"import { globSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
globSync("*.json", { cwd: join(fileURLToPath(dirname(import.meta.url)), "fixtures") });
globSync([join(fileURLToPath(dirname(import.meta.url)), "fixtures/*.json")]);
globSync(resolve(join(fileURLToPath(dirname(import.meta.url)), "fixtures"), "asset.txt"));
for (const name of ["a", "b"]) {
  globSync(resolve(join(fileURLToPath(dirname(import.meta.url)), "fixtures"), name));
}
"#;
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let facts = extract_with_arguments(&parsed.program, true);
    let calls = facts.call_arguments.unwrap();
    let cwd = source.find("globSync(\"*.json\"").unwrap() as u32;
    let cwd = calls[&cwd].path.as_ref().unwrap();
    assert_eq!(cwd.segments, ["fixtures", "*.json"]);
    assert_eq!(cwd.fixed_components(true).collect::<Vec<_>>(), ["fixtures"]);
    assert!(!cwd.unsafe_node_glob_segments, "{cwd:?}");
    assert!(!cwd.unsafe_glob_segments, "{cwd:?}");
    let array = source.find("globSync([join").unwrap() as u32;
    let array = calls[&array].path.as_ref().unwrap();
    assert_eq!(array.module_glob_parents, Some(0));
    assert_eq!(array.anchor, PathAnchor::Unknown);
    let resolved = source.find("globSync(resolve(join").unwrap() as u32;
    let resolved = calls[&resolved].path.as_ref().unwrap();
    assert_eq!(
        resolved.fixed_components(false).collect::<Vec<_>>(),
        ["fixtures", "asset.txt"],
        "{resolved:?}"
    );
    let alternative = source.rfind("globSync(resolve(join").unwrap() as u32;
    let alternative = calls[&alternative].path.as_ref().unwrap();
    assert_eq!(alternative.alternatives.len(), 2, "{alternative:?}");
    assert!(
        alternative.alternatives.iter().all(|atom| atom
            .fixed_components(false)
            .next()
            .map(String::as_str)
            == Some("fixtures")),
        "{alternative:?}"
    );
}

#[test]
fn opaque_non_module_join_prefixes_do_not_keep_fixture_suffixes() {
    let source = r#"import { realpathSync } from "node:fs";
import { globSync } from "node:fs";
import { join } from "node:path";
globSync(join(realpathSync("assets"), "fixtures/*.json"));
"#;
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let facts = extract_with_arguments(&parsed.program, true);
    let calls = facts.call_arguments.unwrap();
    let offset = source.find("globSync(join").unwrap() as u32;
    let origin = calls[&offset].path.as_ref().unwrap();
    assert!(origin.inexact_components);
    assert!(origin.unsafe_node_glob_segments, "{origin:?}");
    assert!(origin.unsafe_glob_segments, "{origin:?}");
    assert!(origin.fixed_components(true).next().is_none(), "{origin:?}");
}

#[test]
fn decoded_module_url_prefixes_do_not_prove_direct_glob_fixtures() {
    let source = r#"import { globSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
globSync(resolve(fileURLToPath(new URL("./%5Bab%5D/", import.meta.url)), "fixtures/*.json"));
globSync(resolve(fileURLToPath(new URL("./data/?v=1", import.meta.url)), "fixtures/*.json"));
globSync(resolve(fileURLToPath(new URL("?v=1", import.meta.url)), "fixtures/*.json"));
globSync(resolve(dirname(fileURLToPath(new URL(".?v=1", import.meta.url))), "fixtures/*.json"));
globSync(resolve(dirname(new URL("./data/?v=1", import.meta.url)), "fixtures/*.json"));
globSync(resolve(fileURLToPath(dirname(import.meta.url)), "fixtures/*.json"));
"#;
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let facts = extract_with_arguments(&parsed.program, true);
    let calls = facts.call_arguments.unwrap();
    let decoded = source
        .find("globSync(resolve(fileURLToPath(new URL")
        .unwrap() as u32;
    let decoded = calls[&decoded].path.as_ref().unwrap();
    assert!(
        decoded.fixed_components(true).next().is_none(),
        "{decoded:?}"
    );
    let query = source
        .find("globSync(resolve(fileURLToPath(new URL(\"./data/")
        .unwrap() as u32;
    let query = calls[&query].path.as_ref().unwrap();
    assert!(
        query
            .fixed_components(true)
            .any(|component| component == "fixtures"),
        "{query:?}"
    );
    let query_only = source
        .find("globSync(resolve(fileURLToPath(new URL(\"?v=1\"")
        .unwrap() as u32;
    let query_only = calls[&query_only].path.as_ref().unwrap();
    assert!(
        query_only
            .fixed_components(true)
            .all(|component| component != "fixtures"),
        "{query_only:?}"
    );
    let directory = source
        .find("globSync(resolve(dirname(fileURLToPath(new URL(\".?v=1\"")
        .unwrap() as u32;
    let directory = calls[&directory].path.as_ref().unwrap();
    assert!(
        directory
            .fixed_components(true)
            .any(|component| component == "fixtures"),
        "{directory:?}"
    );
    assert!(!directory.inexact_components, "{directory:?}");
    let unconverted = source
        .find("globSync(resolve(dirname(new URL(\"./data/")
        .unwrap() as u32;
    let unconverted = calls[&unconverted].path.as_ref().unwrap();
    assert!(
        unconverted
            .fixed_components(true)
            .all(|component| component != "fixtures"),
        "{unconverted:?}"
    );
    let stable = source.rfind("globSync(resolve(fileURLToPath").unwrap() as u32;
    let stable = calls[&stable].path.as_ref().unwrap();
    assert_eq!(
        stable.fixed_components(true).next().map(String::as_str),
        Some("fixtures"),
        "{stable:?}"
    );
}

#[test]
fn escaped_module_urls_do_not_keep_array_parent_steps() {
    let source = r#"import { globSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
globSync([join(fileURLToPath(new URL("../fixtures/%64ata/", import.meta.url)), "*.json")]);
"#;
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let facts = extract_with_arguments(&parsed.program, true);
    let calls = facts.call_arguments.unwrap();
    let offset = source.find("globSync([join").unwrap() as u32;
    let origin = calls[&offset].path.as_ref().unwrap();
    assert_eq!(origin.module_glob_parents, None, "{origin:?}");
}
