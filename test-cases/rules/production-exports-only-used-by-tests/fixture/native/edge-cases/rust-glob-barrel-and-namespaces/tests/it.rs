use rust_glob_barrel_and_namespaces::*;

#[test]
fn verify_resolution_and_consumers() {
    assert_eq!(consumer::call_barrel_and_namespaces(), 44);

    // Barrel shadowed leaf exports (only tests call leaf::own_win and leaf::reexport_win)
    assert_eq!(rust_glob_barrel_and_namespaces::leaf::own_win(), 1);
    assert_eq!(rust_glob_barrel_and_namespaces::leaf::reexport_win(), 3);
    // Barrel winning exports (prod also calls them via top::*)
    assert_eq!(rust_glob_barrel_and_namespaces::mid::own_win(), 2);
    assert_eq!(rust_glob_barrel_and_namespaces::override_src::reexport_win(), 4);

    // Guarded match arms
    assert!(guard_prod_in_guard());
    assert_eq!(guard_prod_in_body(), 5);
    assert!(guard_prod_unshadowed());

    // Namespaces
    assert_eq!(ns_fn_vs_mod(), 10);
    let s = NsStructVsFn { v: 7 };
    assert_eq!(s.v, 7);
    assert_eq!(NsUnitShadowed(), 11);
    assert_eq!(NsTupleShadowed(2), 2);
    assert_eq!(ns_fn_vs_use_mod(), 12);
    assert_eq!(NsUseUnitShadowed(), 13);
    assert_eq!(ns_fn_vs_macro(), 14);
}
