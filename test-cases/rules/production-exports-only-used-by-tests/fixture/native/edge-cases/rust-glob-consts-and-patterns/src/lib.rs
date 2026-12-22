pub mod consumer;

pub struct Ring<const N: usize>(pub [u8; N]);
pub struct GenType;

pub const BUF_SIZE: usize = 8;
pub const UNUSED_BUF_SIZE: usize = 16;
pub const DEF_SIZE: usize = 4;
pub const EXPR_SIZE: usize = 2;
pub const ARR_LEN: usize = 3;
pub const REP_LEN: usize = 5;
pub const CONST_BLK: i32 = 6;
pub const PAT_CONST_BLK: i32 = 7;
pub const RANGE_LO: i32 = 10;
pub const RANGE_HI: i32 = 20;
pub const MATCH_CONST: i32 = 42;
pub const IF_CONST: i32 = 43;
pub struct PatUnit;
pub const SHADOWED_BY_MUT_UNUSED: i32 = 50;
pub fn shadowed_by_mut() -> i32 { 50 }
pub const MACRO_CONST: i32 = 60;
pub fn ext_glob_fn() -> i32 { 70 }

pub fn prod_entry() -> i32 {
    consumer::exercise_consts_and_patterns()
}
