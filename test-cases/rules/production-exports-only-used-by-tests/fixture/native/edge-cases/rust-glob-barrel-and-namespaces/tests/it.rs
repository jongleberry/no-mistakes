use rust_glob_barrel_and_namespaces::*;

#[test]
fn verify_resolution_and_consumers() {
    let expected = if cfg!(unix) { 228 } else { 229 };
    assert_eq!(consumer::call_barrel_and_namespaces(), expected);

    // Barrel shadowed leaf exports (only tests call leaf::own_win, leaf::reexport_win, leaf::BarrelUnit)
    assert_eq!(rust_glob_barrel_and_namespaces::leaf::own_win(), 1);
    assert_eq!(rust_glob_barrel_and_namespaces::leaf::reexport_win(), 3);
    let _bu: rust_glob_barrel_and_namespaces::leaf::BarrelUnit =
        rust_glob_barrel_and_namespaces::leaf::BarrelUnit;
    // Barrel winning exports (prod also calls them via top::*)
    assert_eq!(rust_glob_barrel_and_namespaces::mid::own_win(), 2);
    assert_eq!(rust_glob_barrel_and_namespaces::mid::BarrelUnit(), 99);
    assert_eq!(rust_glob_barrel_and_namespaces::override_src::reexport_win(), 4);

    // Platform cfg-alternative exports (prod calls plat_barrel::* -> credits both)
    assert_eq!(rust_glob_barrel_and_namespaces::plat_unix::plat_helper(), 70);
    assert_eq!(rust_glob_barrel_and_namespaces::plat_win::plat_helper(), 71);

    // Guarded match arms
    assert!(guard_prod_in_guard());
    assert_eq!(guard_prod_in_body(), 5);
    assert!(guard_prod_unshadowed());

    // Namespaces & external use cross-ns safety
    assert_eq!(ns_fn_vs_mod(), 10);
    let s = NsStructVsFn { v: 7 };
    assert_eq!(s.v, 7);
    assert_eq!(NsUnitShadowed(), 11);
    assert_eq!(NsTupleShadowed(2), 2);
    assert_eq!(ns_fn_vs_use_mod(), 12);
    assert_eq!(NsUseUnitShadowed(), 13);
    assert_eq!(ns_fn_vs_macro(), 14);
    assert_eq!(Result(), 15);
}
