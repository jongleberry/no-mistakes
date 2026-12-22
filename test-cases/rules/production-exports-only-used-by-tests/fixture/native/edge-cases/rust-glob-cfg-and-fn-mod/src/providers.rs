// Providers for every binding-form x location x condition test case.
// Each case has a `glob_*` module (imported via `*`) and, where relevant, an `alt_*` / `unix_*` /
// `win_*` / `test_*` module. `tests.rs` references every export so any export not credited to
// production is reported as test-only.

pub mod glob_always_imp { pub fn f_imp() -> i32 { 1 } }
pub mod alt_always_imp { pub fn f_imp() -> i32 { 2 } }

pub mod glob_cfg_imp { pub fn f_cfg_imp() -> i32 { 1 } }
pub mod alt_cfg_imp { pub fn f_cfg_imp() -> i32 { 2 } }

pub mod glob_cfg_attr_imp { pub fn f_cfg_attr() -> i32 { 1 } }
pub mod alt_cfg_attr_imp { pub fn f_cfg_attr() -> i32 { 2 } }

pub mod glob_uw_imp { pub fn f_uw_imp() -> i32 { 1 } }
pub mod unix_uw_imp { pub fn f_uw_imp() -> i32 { 2 } }
pub mod win_uw_imp { pub fn f_uw_imp() -> i32 { 3 } }

pub mod glob_test_imp { pub fn f_test_imp() -> i32 { 1 } }
pub mod alt_test_imp { pub fn f_test_imp() -> i32 { 2 } }

pub mod glob_always_ren { pub fn f_ren() -> i32 { 1 } }
pub mod alt_always_ren { pub fn orig_ren() -> i32 { 2 } }

pub mod glob_cfg_ren { pub fn f_cfg_ren() -> i32 { 1 } }
pub mod alt_cfg_ren { pub fn orig_cfg_ren() -> i32 { 2 } }

pub mod glob_uw_ren { pub fn f_uw_ren() -> i32 { 1 } }
pub mod unix_uw_ren { pub fn orig_u_ren() -> i32 { 2 } }
pub mod win_uw_ren { pub fn orig_w_ren() -> i32 { 3 } }

pub mod glob_test_ren { pub fn f_test_ren() -> i32 { 1 } }
pub mod alt_test_ren { pub fn orig_test_ren() -> i32 { 2 } }

pub mod glob_always_fn { pub fn f_local_fn() -> i32 { 1 } }
pub mod glob_cfg_fn { pub fn f_cfg_fn() -> i32 { 1 } }
pub mod glob_uw_fn { pub fn f_uw_fn() -> i32 { 1 } }
pub mod glob_test_fn { pub fn f_test_fn() -> i32 { 1 } }

pub mod glob_always_const { pub const C_ALWAYS: i32 = 1; }
pub mod glob_cfg_const { pub const C_CFG: i32 = 1; }
pub mod glob_uw_const { pub const C_UW: i32 = 1; }
pub mod glob_test_const { pub const C_TEST: i32 = 1; }

pub mod glob_always_unit { #[derive(PartialEq, Eq)] pub struct UAlways; }
pub mod glob_cfg_unit { #[derive(PartialEq, Eq)] pub struct UCfg; }
pub mod glob_uw_unit { #[derive(PartialEq, Eq)] pub struct UUw; }
pub mod glob_test_unit { #[derive(PartialEq, Eq)] pub struct UTest; }

pub mod glob_always_mod { pub struct MAlways; }
pub mod glob_cfg_mod { pub struct MCfg; }
pub mod glob_uw_mod { pub struct MUw; }
pub mod glob_test_mod { pub struct MTest; }

// Outer-scope cases
pub mod outer_glob_always { pub fn o_always() -> i32 { 1 } }
pub mod outer_alt_always { pub fn o_always() -> i32 { 2 } }
pub mod outer_inner_glob { pub fn o_inner() -> i32 { 1 } }
pub mod outer_outer_alt { pub fn o_inner() -> i32 { 2 } }

pub mod outer_glob_cfg { pub fn o_cfg() -> i32 { 1 } }
pub mod outer_alt_cfg { pub fn o_cfg() -> i32 { 2 } }

pub mod outer_glob_uw { pub fn o_uw() -> i32 { 1 } }
pub mod outer_unix_uw { pub fn o_uw() -> i32 { 2 } }
pub mod outer_win_uw { pub fn o_uw() -> i32 { 3 } }

pub mod outer_glob_test { pub fn o_test() -> i32 { 1 } }
pub mod outer_alt_test { pub fn o_test() -> i32 { 2 } }

// Pattern scope-level stopping: nearer glob imports `fn`, outer glob imports `const`
pub mod pat_outer_const { pub const PAT_TARGET: i32 = 10; }
pub mod pat_inner_fn {
    #[allow(non_snake_case)]
    pub fn PAT_TARGET() -> i32 { 20 }
}
pub mod pat_outer_const_cfg { pub const PAT_CFG: i32 = 30; }
pub mod pat_inner_fn_cfg {
    #[cfg(feature = "alt")]
    #[allow(non_snake_case)]
    pub fn PAT_CFG() -> i32 { 40 }
}

// Nested mod inside a function body
pub mod fn_mod_glob { pub fn fm_glob() -> i32 { 1 } }
pub mod fn_mod_imp_glob { pub fn fm_imp() -> i32 { 1 } }
pub mod fn_mod_imp_alt { pub fn fm_imp() -> i32 { 2 } }
pub mod fn_mod_cfg_glob { pub fn fm_cfg() -> i32 { 1 } }
pub mod fn_mod_cfg_alt { pub fn fm_cfg() -> i32 { 2 } }
pub mod fn_mod_uw_unix { pub fn fm_uw() -> i32 { 1 } }
pub mod fn_mod_uw_win { pub fn fm_uw() -> i32 { 2 } }
pub mod fn_mod_test_glob { pub fn fm_test() -> i32 { 1 } }
pub mod fn_mod_test_alt { pub fn fm_test() -> i32 { 2 } }

// Barrel re-export & glob re-export cases
pub mod b_always_glob { pub fn b_always() -> i32 { 1 } }
pub mod b_always_direct { pub fn b_always() -> i32 { 2 } }

pub mod b_cfg_glob { pub fn b_cfg() -> i32 { 1 } }
pub mod b_cfg_direct { pub fn b_cfg() -> i32 { 2 } }

pub mod b_cfg_own_glob { pub fn b_cfg_own() -> i32 { 1 } }

pub mod b_uw_unix { pub fn b_uw() -> i32 { 1 } }
pub mod b_uw_win { pub fn b_uw() -> i32 { 2 } }

pub mod b_thru_unix { pub fn b_thru() -> i32 { 1 } }
pub mod b_thru_win { pub fn b_thru() -> i32 { 2 } }

pub mod b_cfg_block_glob { pub fn b_blk() -> i32 { 1 } }
pub mod b_cfg_block_alt { pub fn b_blk() -> i32 { 2 } }
