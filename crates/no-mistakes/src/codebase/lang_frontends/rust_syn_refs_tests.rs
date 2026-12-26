use super::*;
use crate::test_support::allocations::observe;

#[test]
fn a_repeated_rust_name_is_copied_only_once() {
    let mut visitor = RefVisitor {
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
