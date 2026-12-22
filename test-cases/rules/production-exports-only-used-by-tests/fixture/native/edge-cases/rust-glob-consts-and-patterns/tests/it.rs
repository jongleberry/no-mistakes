use rust_glob_consts_and_patterns::*;

#[test]
fn verify_consts_and_patterns() {
    assert_eq!(consumer::exercise_consts_and_patterns(), 81);
    let _r: Ring<BUF_SIZE> = Ring([0; 8]);
    let _ur: Ring<UNUSED_BUF_SIZE> = Ring([0; 16]);
    let _gt = GenType;
    let _d: [u8; DEF_SIZE] = [0; 4];
    let _e: Ring<EXPR_SIZE> = Ring([0; 2]);
    let _a: [u8; ARR_LEN] = [0; 3];
    let _rep = [0u8; REP_LEN];
    assert_eq!(CONST_BLK, 6);
    assert_eq!(PAT_CONST_BLK, 7);
    assert_eq!(RANGE_LO, 10);
    assert_eq!(RANGE_HI, 20);
    assert_eq!(MATCH_CONST, 42);
    assert_eq!(IF_CONST, 43);
    let _pu = PatUnit;
    assert_eq!(shadowed_by_mut(), 50);
    assert_eq!(MACRO_CONST, 60);
    assert_eq!(ext_glob_fn(), 70);
}
