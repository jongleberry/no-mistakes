pub mod ambig_a;
pub mod ambig_b;
pub mod other;
pub mod prod_shadowed;
pub mod test_shadowed;

// Direction 1: prod references are shadowed, tests call the real exports -> REPORTED
pub fn prod_explicit_use() -> i32 { 1 }
pub fn prod_renamed_use() -> i32 { 2 }
pub fn prod_same_mod_item() -> i32 { 3 }
pub fn prod_block_item() -> i32 { 4 }
pub fn prod_block_use() -> i32 { 5 }
pub fn prod_local_var() -> i32 { 6 }
pub fn prod_param() -> i32 { 7 }
pub fn prod_closure_param() -> i32 { 8 }
pub fn prod_match_pat() -> i32 { 9 }
pub fn prod_if_let_pat() -> i32 { 10 }
pub fn prod_while_let_pat() -> i32 { 11 }
pub fn prod_for_pat() -> i32 { 12 }

// Direction 1 counterexamples: prod references are NOT shadowed -> CLEAN
pub fn prod_unshadowed_glob() -> i32 { 12 }
pub fn prod_let_rhs_before_bind() -> i32 { 13 }
pub fn prod_cfg_test_item_no_shadow() -> i32 { 14 }

// Direction 2: no prod consumer; test references are shadowed -> CLEAN
pub fn test_explicit_use() -> i32 { 15 }
pub fn test_renamed_use() -> i32 { 16 }
pub fn test_same_mod_item() -> i32 { 17 }
pub fn test_block_item() -> i32 { 18 }
pub fn test_local_var() -> i32 { 19 }
pub fn test_param() -> i32 { 20 }
pub fn test_closure_param() -> i32 { 21 }
pub fn test_pattern_binding() -> i32 { 22 }

// Direction 2 counterexample: no prod consumer; unshadowed test glob reference -> REPORTED
pub fn test_unshadowed_glob() -> i32 { 23 }
