use rust_glob_shadowing::*;

#[test]
fn calls_root_exports() {
    let _ = prod_explicit_use()
        + prod_renamed_use()
        + prod_same_mod_item()
        + prod_block_item()
        + prod_block_use()
        + prod_local_var()
        + prod_param()
        + prod_closure_param()
        + prod_match_pat()
        + prod_if_let_pat()
        + prod_while_let_pat()
        + prod_for_pat()
        + prod_unshadowed_glob()
        + prod_let_rhs_before_bind()
        + prod_cfg_test_item_no_shadow()
        + rust_glob_shadowing::ambig_a::ambig_prod();
}
