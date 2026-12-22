use crate::*;
use crate::other::alt_fn as _;
use crate::other::alt_fn as prod_renamed_use;
use crate::other::prod_explicit_use;

fn prod_same_mod_item() -> i32 { 0 }

#[cfg(test)]
fn prod_cfg_test_item_no_shadow() -> i32 { 0 }

pub fn call_all_shadowed(prod_param: fn() -> i32) -> i32 {
    let a = prod_explicit_use() + prod_renamed_use() + prod_same_mod_item();
    let b = prod_block_item();
    fn prod_block_item() -> i32 { 0 }

    let c = {
        use crate::other::prod_block_use;
        prod_block_use()
    };

    let (prod_local_var, &_) = (|| 0, &0);
    let d = prod_local_var() + prod_param();

    let closure = |prod_closure_param: fn() -> i32| prod_closure_param();
    let e = closure(|| 0);

    let f = match Some(|| 0) {
        Some(prod_match_pat @ _) => prod_match_pat(),
        None => 0,
    };

    let g = if let Some(prod_if_let_pat) = Some(|| 0) && true {
        prod_if_let_pat()
    } else {
        0
    };

    let mut w = 0;
    while let Some(prod_while_let_pat) = Some(|| 0) {
        w += prod_while_let_pat();
        break;
    }

    let mut h = 0;
    for prod_for_pat in [|| 0] {
        h += prod_for_pat();
    }

    let ambig = {
        #[cfg(unix)]
        use crate::ambig_a::*;
        #[cfg(not(unix))]
        use crate::ambig_b::*;
        ambig_prod()
    };

    // Unshadowed counterexamples (all credit root exports as production-used)
    let ok1 = prod_unshadowed_glob();
    let prod_let_rhs_before_bind = prod_let_rhs_before_bind();
    let ok2 = prod_let_rhs_before_bind + prod_cfg_test_item_no_shadow();

    // Keep other::test_explicit_use production-used so fixture findings stay focused on shadowed names
    let keep = crate::other::test_explicit_use();

    a + b + c + d + e + f + g + w + h + ambig + ok1 + ok2 + keep
}
