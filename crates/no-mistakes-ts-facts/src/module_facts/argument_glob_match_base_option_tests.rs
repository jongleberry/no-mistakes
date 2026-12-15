use super::*;
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;

#[test]
fn statically_undefined_match_base_is_disabled_and_unproven_options_stay_enabled() {
    let source = r#"import { realpathSync } from "node:fs";
import { globSync } from "glob";
const disabled = undefined;
const aliasedDisabled = disabled;
const unknownFlag = process.env.MATCH_BASE === "yes";
function scan(options: { matchBase?: boolean }, args: unknown[]) {
  const knownSpread = { matchBase: true };
  const withoutMatchBase = { dot: true };
  globSync("fixtures", { cwd: realpathSync("."), matchBase: undefined });
  globSync("fixtures", { cwd: realpathSync("."), matchBase: disabled });
  globSync("fixtures", { cwd: realpathSync("."), matchBase: aliasedDisabled });
  globSync(["fixtures"], { cwd: process.cwd(), matchBase: undefined });
  globSync("fixtures", { cwd: realpathSync("."), matchBase: null });
  globSync("fixtures", { cwd: realpathSync("."), matchBase: 0 });
  globSync("fixtures", { cwd: realpathSync("."), matchBase: "" });
  globSync("fixtures", { cwd: realpathSync("."), matchBase: unknownFlag });
  globSync("fixtures", { ...options, cwd: realpathSync(".") });
  globSync("fixtures", { matchBase: false, ...options, cwd: realpathSync(".") });
  globSync("fixtures", { ...options, cwd: realpathSync("."), matchBase: false });
  globSync("fixtures", { ...options, cwd: realpathSync("."), matchBase: undefined });
  globSync("fixtures", { ...knownSpread, cwd: realpathSync(".") });
  globSync("fixtures", { ...withoutMatchBase, cwd: realpathSync(".") });
  globSync("fixtures", ...args);
}
"#;
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let facts = extract_with_arguments(&parsed.program, true);
    let calls = facts.call_arguments.unwrap();
    let has_fixture = |offset: u32| {
        calls[&offset]
            .path
            .as_ref()
            .unwrap()
            .fixed_components(true)
            .any(|component| component == "fixtures")
    };
    for needle in [
        "matchBase: undefined",
        "matchBase: disabled",
        "matchBase: aliasedDisabled",
        "matchBase: null",
        "matchBase: 0",
        "matchBase: \"\"",
        "...options, cwd: realpathSync(\".\"), matchBase: false",
        "...withoutMatchBase",
    ] {
        let property = source.find(needle).unwrap();
        let offset = source[..property].rfind("globSync(\"fixtures\"").unwrap() as u32;
        assert!(has_fixture(offset), "{needle}");
    }
    let array_undefined = source.find("globSync([\"fixtures\"]").unwrap() as u32;
    assert!(has_fixture(array_undefined));
    for needle in [
        "matchBase: unknownFlag",
        "...options, cwd: realpathSync(\".\") });",
        "matchBase: false, ...options",
        "...knownSpread",
        "...args",
    ] {
        let property = source.find(needle).unwrap();
        let offset = source[..property].rfind("globSync(\"fixtures\"").unwrap() as u32;
        assert!(!has_fixture(offset), "{needle}");
    }
    let override_undefined = source.rfind("matchBase: undefined });").unwrap();
    let offset = source[..override_undefined]
        .rfind("globSync(\"fixtures\"")
        .unwrap() as u32;
    assert!(has_fixture(offset));
}
