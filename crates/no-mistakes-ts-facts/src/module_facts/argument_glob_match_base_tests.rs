use super::*;
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;

#[test]
fn match_base_basename_is_not_fixture_containment_evidence() {
    let source = r#"import { realpathSync } from "node:fs";
import { globSync } from "glob";
import * as globstar from "glob";
import { globSync as nodeGlobSync } from "node:fs";
import { join, normalize } from "node:path";
const alias = globSync;
const { globSync: requiredGlobSync } = require("glob");
const requiredGlob = require("glob");
globSync("fixtures", { cwd: realpathSync("."), matchBase: true });
globSync("fixtures", { cwd: join(realpathSync("."), "fixtures"), matchBase: true });
globSync("fixtures", { cwd: realpathSync("."), matchBase: false });
globstar.globSync("fixtures", { cwd: realpathSync("."), matchBase: true });
alias("fixtures", { cwd: realpathSync("."), matchBase: true });
globSync("fixtures", { cwd: realpathSync(".") });
globSync("fixtures");
nodeGlobSync("fixtures", { cwd: realpathSync("."), matchBase: true });
globSync(["fixtures"], { cwd: realpathSync("."), matchBase: true });
globSync("./fixtures", { cwd: realpathSync("."), matchBase: true });
globSync(join(import.meta.dirname, "fixtures"), { matchBase: true });
globSync(join("tests", "fixtures"), { matchBase: true });
globSync(join("./fixtures"), { matchBase: true });
globSync(join("foo", "../fixtures"), { matchBase: true });
globSync(normalize("./fixtures"), { matchBase: true });
globSync(normalize("fixtures/"), { matchBase: true });
requiredGlobSync("fixtures", { cwd: realpathSync("."), matchBase: true });
requiredGlob.globSync("fixtures", { cwd: realpathSync("."), matchBase: true });
"#;
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let facts = extract_with_arguments(&parsed.program, true);
    let calls = facts.call_arguments.unwrap();
    let recursive = source.find("globSync(\"fixtures\"").unwrap() as u32;
    let recursive = calls[&recursive].path.as_ref().unwrap();
    assert!(
        recursive
            .fixed_components(true)
            .all(|component| component != "fixtures"),
        "{recursive:?}"
    );
    let literal_cwd = source.find("join(realpathSync").unwrap();
    let literal_cwd = source[..literal_cwd]
        .rfind("globSync(\"fixtures\"")
        .unwrap() as u32;
    let literal_cwd = calls[&literal_cwd].path.as_ref().unwrap();
    assert_eq!(
        literal_cwd
            .fixed_components(true)
            .next()
            .map(String::as_str),
        Some("fixtures"),
        "{literal_cwd:?}"
    );
    let plain = source.find("matchBase: false").unwrap();
    let plain = source[..plain].rfind("globSync(\"fixtures\"").unwrap() as u32;
    let plain = calls[&plain].path.as_ref().unwrap();
    assert_eq!(
        plain.fixed_components(true).next().map(String::as_str),
        Some("fixtures"),
        "{plain:?}"
    );
    for needle in [
        "globSync(\"./fixtures",
        "globSync(join(import.meta.dirname",
        "globSync(join(\"tests\", \"fixtures\"",
    ] {
        let offset = source.find(needle).unwrap() as u32;
        let origin = calls[&offset].path.as_ref().unwrap();
        assert!(
            origin
                .fixed_components(true)
                .any(|component| component == "fixtures"),
            "{origin:?}"
        );
    }
    for needle in [
        "globSync(\"fixtures\", { cwd: realpathSync(\".\") });",
        "globSync(\"fixtures\");",
    ] {
        let offset = source.find(needle).unwrap() as u32;
        let origin = calls[&offset].path.as_ref().unwrap();
        assert_eq!(
            origin.fixed_components(true).next().map(String::as_str),
            Some("fixtures"),
            "{origin:?}"
        );
    }
    let trailing = source.find("globSync(normalize(\"fixtures/\"").unwrap() as u32;
    let trailing = calls[&trailing].path.as_ref().unwrap();
    assert!(
        trailing
            .fixed_components(true)
            .any(|component| component == "fixtures"),
        "{trailing:?}"
    );
    for needle in [
        "globSync(join(\"./fixtures\"",
        "globSync(join(\"foo\", \"../fixtures\"",
        "globSync(normalize(\"./fixtures\"",
    ] {
        let offset = source.find(needle).unwrap() as u32;
        let origin = calls[&offset].path.as_ref().unwrap();
        assert!(
            origin
                .fixed_components(true)
                .all(|component| component != "fixtures"),
            "{origin:?}"
        );
    }
    for needle in ["requiredGlobSync(\"fixtures", "requiredGlob.globSync"] {
        let offset = source.find(needle).unwrap() as u32;
        let origin = calls[&offset].path.as_ref().unwrap();
        assert!(
            origin
                .fixed_components(true)
                .all(|component| component != "fixtures"),
            "{origin:?}"
        );
    }
    let array = source.rfind("globSync([\"fixtures\"]").unwrap() as u32;
    let array = calls[&array].path.as_ref().unwrap();
    assert!(
        array
            .fixed_components(true)
            .all(|component| component != "fixtures"),
        "{array:?}"
    );
    for needle in ["globstar.globSync", "alias(\"fixtures", "nodeGlobSync"] {
        let offset = if needle == "nodeGlobSync" {
            source.rfind(needle).unwrap()
        } else {
            source.find(needle).unwrap()
        } as u32;
        let origin = calls[&offset].path.as_ref().unwrap();
        let fixture = origin.fixed_components(true).next().map(String::as_str);
        if needle == "nodeGlobSync" {
            assert_eq!(fixture, Some("fixtures"), "{origin:?}");
        } else {
            assert_eq!(fixture, None, "{origin:?}");
        }
    }
}
