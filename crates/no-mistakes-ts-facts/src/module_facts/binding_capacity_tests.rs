use super::{extract_with_arguments, TypeScriptModuleFacts};
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;
use std::path::PathBuf;

fn facts(file: &str) -> TypeScriptModuleFacts {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/typescript-module-facts")
        .join(file);
    let source = std::fs::read_to_string(path).unwrap();
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, &source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    extract_with_arguments(&parsed.program, false)
}

#[test]
fn module_bindings_fit_the_symbol_count_including_type_aliases() {
    let facts = facts("all-type-imports.ts");
    let names: Vec<_> = facts.bindings.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, ["Shape", "Extra", "Combined"]);
    assert_eq!(facts.bindings.capacity(), names.len());
    assert!(facts.imports[0].type_only);
    assert_eq!(facts.imports[0].bindings.capacity(), 2);
    assert!(!facts.imports[1].type_only);
    assert_eq!(facts.imports[1].bindings.capacity(), 0);
}

#[test]
fn import_bindings_fit_each_declaration_and_link_to_the_original_symbols() {
    let facts = facts("bindings.ts");
    let declarations: Vec<_> = facts
        .imports
        .iter()
        .map(|import| {
            assert_eq!(import.bindings.capacity(), import.bindings.len());
            import
                .bindings
                .iter()
                .map(|binding| {
                    let symbol = &facts.bindings[binding.binding_id];
                    assert!(symbol.imported);
                    assert_eq!(symbol.name, binding.local);
                    binding.local.as_str()
                })
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(
        declarations,
        [
            vec!["DefaultValue", "alias", "Shape", "onlyType"],
            vec!["TypeDefault"],
            vec!["namespace"],
            vec![],
        ]
    );
    assert_eq!(facts.imports[3].specifier, "./side-effect");
}
