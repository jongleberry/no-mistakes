#![allow(non_snake_case, dead_code)]

use crate::*;
use std::fmt::Result;

mod ns_fn_vs_mod {}
fn NsStructVsFn() {}
struct NsUnitShadowed;
struct NsTupleShadowed(i32);
use crate::leaf as ns_fn_vs_use_mod;
use crate::override_src::NsUseUnitShadowed;

macro_rules! ns_fn_vs_macro {
    () => { 0 };
}

pub fn call_barrel_and_namespaces() -> i32 {
    // Barrel precedence through multi-level chain top -> mid -> leaf
    // BarrelUnit() calls mid::BarrelUnit (VALUE), leaving leaf::BarrelUnit (TYPE) unused by prod
    let barrel_sum = {
        use crate::top::*;
        let ow = own_win();
        let rw = reexport_win();
        let bu = BarrelUnit();
        assert_eq!(ow, 2);
        assert_eq!(rw, 4);
        assert_eq!(bu, 99);
        ow + rw + bu
    };

    // Platform cfg-alternative glob re-exports credit both unix and non-unix targets
    let plat = {
        use crate::plat_barrel::*;
        plat_helper()
    };

    // Guarded match arms: shadowed in guard and in body
    let g1 = match Some(|| true) {
        Some(guard_prod_in_guard) if guard_prod_in_guard() => 0,
        _ => 1,
    };
    let g2 = match Some(|| 0) {
        Some(guard_prod_in_body) if true => guard_prod_in_body(),
        _ => 1,
    };
    // Guarded match arm clean twin: unshadowed call in guard
    let g3 = match Some(1) {
        Some(_) if guard_prod_unshadowed() => 1,
        _ => 0,
    };

    // Namespace separation: type/mod/macro do not shadow value; fn does not shadow named struct
    let n1 = ns_fn_vs_mod();
    assert_eq!(n1, 10);
    let n2: NsStructVsFn = NsStructVsFn { v: 1 };
    let _u = NsUnitShadowed;
    let _t = NsTupleShadowed(1);
    let n3 = ns_fn_vs_use_mod();
    assert_eq!(n3, 12);
    let _uu = NsUseUnitShadowed;
    let n4 = ns_fn_vs_macro();
    assert_eq!(n4, 14);

    // External type `use std::fmt::Result` does not shadow value `Result()` in rustc
    let n5 = Result();
    assert_eq!(n5, 15);
    let _ok: Result = Ok(());

    barrel_sum + plat + g1 + g2 + g3 + n1 + n2.v + n3 + n4 + n5
}

#[test]
fn test_guarded_match_and_external_shadowed() {
    match Some(|| true) {
        Some(guard_test_shadowed) if guard_test_shadowed() => {
            assert!(guard_test_shadowed());
        }
        _ => unreachable!(),
    }

    // External `use` (plain, renamed, block-level, barrel) shadows glob in test context
    let _ok: Result = Ok(());
    use std::mem::drop as ext_helper;
    ext_helper(1);
    {
        use core::mem::drop as ext_block;
        ext_block(2);
    }
    {
        use crate::ext_barrel_mod::*;
        ext_barrel(3);
    }
}
