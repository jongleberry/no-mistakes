// Outer-scope cases + pattern scope-level stopping.

pub mod o_always {
    #[allow(unused_imports)]
    use crate::providers::outer_glob_always::*;
    use crate::providers::outer_alt_always::o_always;
    pub fn run() -> i32 { o_always() }
}

pub mod o_inner_glob_shadows_outer_imp {
    #[allow(unused_imports)]
    use crate::providers::outer_outer_alt::o_inner;
    pub fn run() -> i32 {
        use crate::providers::outer_inner_glob::*;
        o_inner()
    }
}

pub mod o_outer_vs_outer_glob {
    #[allow(unused_imports)]
    use crate::providers::outer_glob_cfg::*;
    #[cfg(feature = "alt")]
    use crate::providers::outer_alt_cfg::o_cfg;
    pub fn run() -> i32 {
        // Reference inside fn body sees outer scope's conditional import + outer glob.
        o_cfg()
    }
}

pub mod o_uw {
    #[allow(unused_imports)]
    use crate::providers::outer_glob_uw::*;
    #[cfg(unix)]
    use crate::providers::outer_unix_uw::o_uw;
    #[cfg(windows)]
    use crate::providers::outer_win_uw::o_uw;
    pub fn run() -> i32 { o_uw() }
}

pub mod o_test {
    #[allow(unused_imports)]
    use crate::providers::outer_glob_test::*;
    #[cfg(test)]
    #[allow(unused_imports)]
    use crate::providers::outer_alt_test::o_test;
    pub fn run() -> i32 { o_test() }
}

// Module-item shadowing in TYPE namespace (always vs cfg vs uw vs test)
pub mod o_mod_always {
    #[allow(unused_imports)]
    use crate::providers::glob_always_mod::*;
    #[allow(non_snake_case)]
    mod MAlways { pub fn v() -> i32 { 1 } }
    pub fn run() -> i32 { MAlways::v() }
}

pub mod o_mod_cfg {
    #[allow(unused_imports)]
    use crate::providers::glob_cfg_mod::*;
    #[cfg(feature = "alt")]
    #[allow(non_snake_case)]
    mod MCfg { pub fn v() -> i32 { 1 } }
    #[cfg(not(feature = "alt"))]
    pub fn run() -> i32 { let _: MCfg = MCfg; 1 }
    #[cfg(feature = "alt")]
    pub fn run() -> i32 { MCfg::v() }
}

pub mod o_mod_uw {
    #[allow(unused_imports)]
    use crate::providers::glob_uw_mod::*;
    #[cfg(unix)]
    #[allow(non_snake_case)]
    mod MUw { pub fn v() -> i32 { 1 } }
    #[cfg(windows)]
    #[allow(non_snake_case)]
    mod MUw { pub fn v() -> i32 { 2 } }
    #[cfg(not(any(unix, windows)))]
    pub fn run() -> i32 { let _: MUw = MUw; 0 }
    #[cfg(any(unix, windows))]
    pub fn run() -> i32 { MUw::v() }
}

pub mod o_mod_test {
    #[allow(unused_imports)]
    use crate::providers::glob_test_mod::*;
    #[cfg(test)]
    #[allow(non_snake_case)]
    mod MTest { pub fn v() -> i32 { 1 } }
    #[cfg(not(test))]
    pub fn run() -> i32 { let _: MTest = MTest; 1 }
    #[cfg(test)]
    pub fn run() -> i32 { MTest::v() }
}

// Plain pattern stops at first scope level with ANY visible unconditional value:
// nearer glob imports `fn PAT_TARGET`, hiding outer glob's `const PAT_TARGET`, so `let PAT_TARGET`
// binds a fresh local and does NOT credit `pat_outer_const::PAT_TARGET`.
pub mod pat_nearer_fn_hides_outer_const {
    #[allow(unused_imports)]
    use crate::providers::pat_outer_const::*;
    pub fn run(x: i32) -> i32 {
        #[allow(unused_imports)]
        use crate::providers::pat_inner_fn::*;
        #[allow(non_snake_case)]
        let PAT_TARGET = x;
        PAT_TARGET
    }
}

// When the nearer glob's `fn PAT_CFG` is `#[cfg(feature = "alt")]`, it is conditional and does NOT
// hide the outer glob's `const PAT_CFG`, so `PAT_CFG` in the pattern still credits `pat_outer_const_cfg::PAT_CFG`.
pub mod pat_nearer_cfg_fn_keeps_outer_const {
    #[allow(unused_imports)]
    use crate::providers::pat_outer_const_cfg::*;
    pub fn run(x: i32) -> i32 {
        #[allow(unused_imports)]
        use crate::providers::pat_inner_fn_cfg::*;
        #[allow(non_snake_case, unreachable_patterns)]
        match x {
            PAT_CFG => 1,
            _ => 0,
        }
    }
}
