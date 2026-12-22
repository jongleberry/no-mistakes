pub mod barrels;
pub mod fn_mod;
pub mod outer_scope;
pub mod providers;
pub mod same_scope;

#[cfg(test)]
mod tests;

fn run_barrels() -> i32 {
    use barrels::barrel_always::*;
    use barrels::barrel_cfg_reexport::*;
    use barrels::barrel_cfg_own::*;
    use barrels::barrel_uw_glob::*;
    use barrels::barrel_explicit_thru_glob::*;
    b_always() + b_cfg() + b_cfg_own() + b_uw() + b_thru()
}

#[no_mangle]
pub extern "C" fn entry() -> i32 {
    same_scope::s_always_imp::run()
        + same_scope::s_cfg_imp::run()
        + same_scope::s_cfg_attr_imp::run()
        + same_scope::s_uw_imp::run()
        + same_scope::s_test_imp::run()
        + same_scope::s_always_ren::run()
        + same_scope::s_cfg_ren::run()
        + same_scope::s_uw_ren::run()
        + same_scope::s_test_ren::run()
        + same_scope::s_always_fn::run()
        + same_scope::s_cfg_fn::run()
        + same_scope::s_uw_fn::run()
        + same_scope::s_test_fn::run()
        + same_scope::s_always_const::run(2)
        + same_scope::s_cfg_const::run(2)
        + same_scope::s_uw_const::run(2)
        + same_scope::s_test_const::run(2)
        + i32::from(same_scope::s_always_unit::run())
        + i32::from(same_scope::s_cfg_unit::run())
        + i32::from(same_scope::s_uw_unit::run())
        + i32::from(same_scope::s_test_unit::run())
        + same_scope::s_cfg_block::run()
        + outer_scope::o_always::run()
        + outer_scope::o_inner_glob_shadows_outer_imp::run()
        + outer_scope::o_outer_vs_outer_glob::run()
        + outer_scope::o_uw::run()
        + outer_scope::o_test::run()
        + outer_scope::o_mod_always::run()
        + outer_scope::o_mod_cfg::run()
        + outer_scope::o_mod_uw::run()
        + outer_scope::o_mod_test::run()
        + outer_scope::pat_nearer_fn_hides_outer_const::run(1)
        + outer_scope::pat_nearer_cfg_fn_keeps_outer_const::run(1)
        + fn_mod::run_fn_mod_glob()
        + fn_mod::run_fn_mod_always_imp()
        + fn_mod::run_fn_mod_cfg_imp()
        + fn_mod::run_fn_mod_uw_imp()
        + fn_mod::run_fn_mod_test_imp()
        + run_barrels()
}
