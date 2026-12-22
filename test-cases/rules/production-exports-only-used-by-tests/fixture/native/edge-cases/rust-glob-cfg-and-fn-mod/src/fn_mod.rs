// Nested `mod` declared inside a function body: its `use` items must be recorded.

pub fn run_fn_mod_glob() -> i32 {
    mod inner {
        use crate::providers::fn_mod_glob::*;
        pub fn go() -> i32 { fm_glob() }
    }
    inner::go()
}

pub fn run_fn_mod_always_imp() -> i32 {
    mod inner {
        #[allow(unused_imports)]
        use crate::providers::fn_mod_imp_glob::*;
        use crate::providers::fn_mod_imp_alt::fm_imp;
        pub fn go() -> i32 { fm_imp() }
    }
    inner::go()
}

pub fn run_fn_mod_cfg_imp() -> i32 {
    mod inner {
        #[allow(unused_imports)]
        use crate::providers::fn_mod_cfg_glob::*;
        #[cfg(feature = "alt")]
        use crate::providers::fn_mod_cfg_alt::fm_cfg;
        pub fn go() -> i32 { fm_cfg() }
    }
    inner::go()
}

pub fn run_fn_mod_uw_imp() -> i32 {
    mod inner {
        #[cfg(unix)]
        use crate::providers::fn_mod_uw_unix::fm_uw;
        #[cfg(windows)]
        use crate::providers::fn_mod_uw_win::fm_uw;
        pub fn go() -> i32 { fm_uw() }
    }
    inner::go()
}

pub fn run_fn_mod_test_imp() -> i32 {
    mod inner {
        #[allow(unused_imports)]
        use crate::providers::fn_mod_test_glob::*;
        #[cfg(test)]
        #[allow(unused_imports)]
        use crate::providers::fn_mod_test_alt::fm_test;
        pub fn go() -> i32 { fm_test() }
    }
    inner::go()
}
