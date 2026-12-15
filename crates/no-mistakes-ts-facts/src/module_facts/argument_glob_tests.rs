use super::*;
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
