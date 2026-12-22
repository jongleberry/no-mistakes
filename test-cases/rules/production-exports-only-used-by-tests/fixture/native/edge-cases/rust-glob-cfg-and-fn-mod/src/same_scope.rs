// Same-scope shadowing & cfg-gating cases.

pub mod s_always_imp {
    #[allow(unused_imports)]
    use crate::providers::glob_always_imp::*;
    use crate::providers::alt_always_imp::f_imp;
    pub fn run() -> i32 { f_imp() }
}

pub mod s_cfg_imp {
    #[allow(unused_imports)]
    use crate::providers::glob_cfg_imp::*;
    #[cfg(feature = "alt")]
    use crate::providers::alt_cfg_imp::f_cfg_imp;
    pub fn run() -> i32 { f_cfg_imp() }
}

pub mod s_cfg_attr_imp {
    #[allow(unused_imports)]
    use crate::providers::glob_cfg_attr_imp::*;
    #[cfg_attr(feature = "alt", allow(unused_imports))]
    use crate::providers::alt_cfg_attr_imp::f_cfg_attr;
    pub fn run() -> i32 { f_cfg_attr() }
}

pub mod s_uw_imp {
    #[allow(unused_imports)]
    use crate::providers::glob_uw_imp::*;
    #[cfg(unix)]
    use crate::providers::unix_uw_imp::f_uw_imp;
    #[cfg(windows)]
    use crate::providers::win_uw_imp::f_uw_imp;
    pub fn run() -> i32 { f_uw_imp() }
}

pub mod s_test_imp {
    #[allow(unused_imports)]
    use crate::providers::glob_test_imp::*;
    #[cfg(test)]
    #[allow(unused_imports)]
    use crate::providers::alt_test_imp::f_test_imp;
    pub fn run() -> i32 { f_test_imp() }
}

pub mod s_always_ren {
    #[allow(unused_imports)]
    use crate::providers::glob_always_ren::*;
    use crate::providers::alt_always_ren::orig_ren as f_ren;
    pub fn run() -> i32 { f_ren() }
}

pub mod s_cfg_ren {
    #[allow(unused_imports)]
    use crate::providers::glob_cfg_ren::*;
    #[cfg(feature = "alt")]
    use crate::providers::alt_cfg_ren::orig_cfg_ren as f_cfg_ren;
    pub fn run() -> i32 { f_cfg_ren() }
}

pub mod s_uw_ren {
    #[allow(unused_imports)]
    use crate::providers::glob_uw_ren::*;
    #[cfg(unix)]
    use crate::providers::unix_uw_ren::orig_u_ren as f_uw_ren;
    #[cfg(windows)]
    use crate::providers::win_uw_ren::orig_w_ren as f_uw_ren;
    pub fn run() -> i32 { f_uw_ren() }
}

pub mod s_test_ren {
    #[allow(unused_imports)]
    use crate::providers::glob_test_ren::*;
    #[cfg(test)]
    #[allow(unused_imports)]
    use crate::providers::alt_test_ren::orig_test_ren as f_test_ren;
    pub fn run() -> i32 { f_test_ren() }
}

pub mod s_always_fn {
    #[allow(unused_imports)]
    use crate::providers::glob_always_fn::*;
    fn f_local_fn() -> i32 { 2 }
    pub fn run() -> i32 { f_local_fn() }
}

pub mod s_cfg_fn {
    #[allow(unused_imports)]
    use crate::providers::glob_cfg_fn::*;
    #[cfg(feature = "alt")]
    fn f_cfg_fn() -> i32 { 2 }
    pub fn run() -> i32 { f_cfg_fn() }
}

pub mod s_uw_fn {
    #[allow(unused_imports)]
    use crate::providers::glob_uw_fn::*;
    #[cfg(unix)]
    fn f_uw_fn() -> i32 { 2 }
    #[cfg(windows)]
    fn f_uw_fn() -> i32 { 3 }
    pub fn run() -> i32 { f_uw_fn() }
}

pub mod s_test_fn {
    #[allow(unused_imports)]
    use crate::providers::glob_test_fn::*;
    #[cfg(test)]
    fn f_test_fn() -> i32 { 2 }
    pub fn run() -> i32 { f_test_fn() }
}

pub mod s_always_const {
    #[allow(unused_imports)]
    use crate::providers::glob_always_const::*;
    const C_ALWAYS: i32 = 2;
    pub fn run(x: i32) -> i32 { match x { C_ALWAYS => 1, _ => 0 } }
}

pub mod s_cfg_const {
    #[allow(unused_imports)]
    use crate::providers::glob_cfg_const::*;
    #[cfg(feature = "alt")]
    const C_CFG: i32 = 2;
    pub fn run(x: i32) -> i32 { match x { C_CFG => 1, _ => 0 } }
}

pub mod s_uw_const {
    #[allow(unused_imports)]
    use crate::providers::glob_uw_const::*;
    #[cfg(unix)]
    const C_UW: i32 = 2;
    #[cfg(windows)]
    const C_UW: i32 = 3;
    pub fn run(x: i32) -> i32 { match x { C_UW => 1, _ => 0 } }
}

pub mod s_test_const {
    #[allow(unused_imports)]
    use crate::providers::glob_test_const::*;
    #[cfg(test)]
    const C_TEST: i32 = 2;
    pub fn run(x: i32) -> i32 { match x { C_TEST => 1, _ => 0 } }
}

pub mod s_always_unit {
    #[allow(unused_imports)]
    use crate::providers::glob_always_unit::*;
    #[derive(PartialEq, Eq)]
    struct UAlways;
    pub fn run() -> bool { UAlways == UAlways }
}

pub mod s_cfg_unit {
    #[allow(unused_imports)]
    use crate::providers::glob_cfg_unit::*;
    #[cfg(feature = "alt")]
    #[derive(PartialEq, Eq)]
    struct UCfg;
    pub fn run() -> bool { UCfg == UCfg }
}

pub mod s_uw_unit {
    #[allow(unused_imports)]
    use crate::providers::glob_uw_unit::*;
    #[cfg(unix)]
    #[derive(PartialEq, Eq)]
    struct UUw;
    #[cfg(windows)]
    #[derive(PartialEq, Eq)]
    struct UUw;
    pub fn run() -> bool { UUw == UUw }
}

pub mod s_test_unit {
    #[allow(unused_imports)]
    use crate::providers::glob_test_unit::*;
    #[cfg(test)]
    #[derive(PartialEq, Eq)]
    struct UTest;
    pub fn run() -> bool { UTest == UTest }
}

pub mod s_cfg_block {
    #[allow(unused_imports)]
    use crate::providers::b_cfg_block_glob::*;
    pub fn run() -> i32 {
        #[cfg(feature = "alt")]
        {
            use crate::providers::b_cfg_block_alt::b_blk;
            return b_blk();
        }
        #[allow(unreachable_code)]
        b_blk()
    }
}
