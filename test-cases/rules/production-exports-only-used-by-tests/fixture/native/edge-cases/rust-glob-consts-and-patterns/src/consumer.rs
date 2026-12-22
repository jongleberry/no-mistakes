#![allow(non_snake_case, unused_variables, unused_assignments)]

use crate::*;

struct DefRing<const N: usize = DEF_SIZE>([u8; N]);

pub fn exercise_consts_and_patterns() -> i32 {
    let r1: Ring<BUF_SIZE> = Ring([0; 8]);
    let _g: Box<GenType> = Box::new(GenType);
    let _def: DefRing = DefRing([0; 4]);
    let r2: Ring<{ EXPR_SIZE }> = Ring([0; 2]);

    // Array & repeat lengths
    let arr: [u8; ARR_LEN] = [0, 0, 0];
    let rep = [0u8; REP_LEN];

    // Const blocks (expr & guard)
    let cb = const { CONST_BLK };
    let pcb = match 7 {
        x if x == const { PAT_CONST_BLK } => 1,
        _ => 0,
    };

    // Range pattern bounds
    let rng = match 15 {
        RANGE_LO..=RANGE_HI => 1,
        _ => 0,
    };

    // Plain Pat::Ident referencing consts (glob, explicit use, local const) and unit/struct pats
    let mc = match 42 {
        MATCH_CONST => MATCH_CONST,
        _ => 0,
    };
    let ec = {
        use crate::IF_CONST;
        if let IF_CONST = 43 { 1 } else { 0 }
    };
    const LOCAL_PAT_CONST: i32 = 9;
    let lc = match 9 {
        LOCAL_PAT_CONST => LOCAL_PAT_CONST,
        _ => 0,
    };
    let pu = match PatUnit {
        PatUnit => 1,
    };
    struct LocalStruct { f: i32 }
    let ps = match (LocalStruct { f: 0 }) {
        LocalStruct { f } => f,
    };

    // Macro token reference
    assert_eq!(MACRO_CONST, 60);

    // Unresolved external glob in scope: plain Pat::Ident does not shadow, `mut` still shadows
    let (sm, eg) = {
        use std::option::Option::*;
        let s = match 1 {
            mut shadowed_by_mut => {
                shadowed_by_mut += 1;
                shadowed_by_mut
            }
        };
        let e = match Some(|| 0) {
            Some(ext_glob_fn) => ext_glob_fn(),
            None => 0,
        };
        (s, e)
    };

    (r1.0.len() + r2.0.len() + arr.len() + rep.len()) as i32 + cb + pcb + rng + mc + ec + lc + pu + ps + sm + eg
}
