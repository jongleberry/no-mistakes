use super::*;
use crate::test_support::allocations::observe;

#[test]
fn a_repeated_rust_name_is_copied_only_once() {
    let mut visitor = RefVisitor {
        hidden_receivers: &mut crate::fx::fx_set(),
        generated: false,
        in_opaque: false,
        opaque_refs: crate::fx::fx_set(),
        capture_lines: &mut BTreeMap::new(),
        references: crate::fx::fx_set(),
        paths: crate::fx::fx_set(),
        path: String::new(),
        method_calls: crate::fx::fx_set(),
        words: Default::default(),
        renames: Vec::new(),
        imported: Vec::new(),
        collect_local_names: false,
    };
    let [keyword, module, name] = ["crate", "shape", "Shape"].map(|name| {
        let span = proc_macro2::Span::call_site();
        Ident::new(name, span)
    });
    let mut read_path = || {
        visitor.record_ident(&keyword);
        visitor.push_segment(&module);
        visitor.push_segment(&name);
        visitor.finish_path();
        visitor.record_name("Shape");
    };
    let ((), first) = observe(&mut read_path);
    assert!(first > 0);
    let ((), repeated) = observe(&mut read_path);
    assert_eq!(repeated, 0, "every name and path is already recorded");
    assert_eq!(visitor.references.len(), 2);
    assert!(visitor.paths.contains("crate.shape.Shape"));
}

#[test]
fn matches_macro_keeps_bare_constant_patterns_opaque() {
    let path = no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/rust-name-resolution/crates/shop/src/scoped/patterns.rs",
    );
    let source = std::fs::read_to_string(path).expect("read patterns fixture");
    let file = syn::parse_file(&source).expect("parse patterns fixture");
    let mut captures = BTreeMap::new();
    let mut members = RustMembers::default();
    collect_references(&file, None, &mut captures, &mut members, false);
    assert!(members.has_opaque_ref("STEP"), "{:?}", members.opaque_refs);
}

#[test]
fn rust_imports_modules_and_qualified_calls_keep_their_names() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/name-resolution/lib.rs"
    ));
    let file = syn::parse_file(source).unwrap();
    let sources = crate::codebase::lang_frontends::test_support::store_for(&[]);
    let members = super::super::extract_rust_syn(&file, None, true, &sources).members;
    let modules: Vec<_> = members
        .items
        .definitions
        .iter()
        .filter(|def| def.kind == "module")
        .map(|def| &def.name)
        .collect();
    let conversion = members
        .items
        .uses
        .iter()
        .find(|usage| usage.name == "from")
        .unwrap();
    insta::assert_debug_snapshot!((
        modules,
        members.local_names,
        members.renames,
        conversion.written.segments.as_slice(),
        members.exports_complete,
    ));
}

#[test]
fn rust_item_collection_requires_an_explicit_opt_out_and_reference_demand_wins() {
    use crate::codebase::lang_frontends::test_support::store_for;

    let file = syn::parse_file(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/name-resolution/lib.rs"
    )))
    .unwrap();
    let extract = |sources: &_| super::super::extract_rust_syn(&file, None, true, sources).members;
    let open = store_for(&[]);
    let full = extract(&open);
    assert!(!full.items.definitions.is_empty());
    assert!(!full.items.uses.is_empty());

    let traversal = store_for(&[]);
    traversal.declare_no_rust_item_queries();
    let mut graph_only = full.clone();
    graph_only.items = Default::default();
    assert_eq!(extract(&traversal), graph_only);

    for references_first in [false, true] {
        let shared = store_for(&[]);
        if references_first {
            shared.request_rust_origins();
        }
        shared.declare_no_rust_item_queries();
        if !references_first {
            shared.request_rust_origins();
        }
        assert_eq!(extract(&shared), full);
    }
}
