// Reference every provider export with qualified paths so any export without production credit is reported.

#[test]
fn exercise_all_providers() {
    let _ = crate::providers::glob_always_imp::f_imp() + crate::providers::alt_always_imp::f_imp();
    let _ = crate::providers::glob_cfg_imp::f_cfg_imp() + crate::providers::alt_cfg_imp::f_cfg_imp();
    let _ = crate::providers::glob_cfg_attr_imp::f_cfg_attr() + crate::providers::alt_cfg_attr_imp::f_cfg_attr();
    let _ = crate::providers::glob_uw_imp::f_uw_imp()
        + crate::providers::unix_uw_imp::f_uw_imp()
        + crate::providers::win_uw_imp::f_uw_imp();
    let _ = crate::providers::glob_test_imp::f_test_imp() + crate::providers::alt_test_imp::f_test_imp();

    let _ = crate::providers::glob_always_ren::f_ren() + crate::providers::alt_always_ren::orig_ren();
    let _ = crate::providers::glob_cfg_ren::f_cfg_ren() + crate::providers::alt_cfg_ren::orig_cfg_ren();
    let _ = crate::providers::glob_uw_ren::f_uw_ren()
        + crate::providers::unix_uw_ren::orig_u_ren()
        + crate::providers::win_uw_ren::orig_w_ren();
    let _ = crate::providers::glob_test_ren::f_test_ren() + crate::providers::alt_test_ren::orig_test_ren();

    let _ = crate::providers::glob_always_fn::f_local_fn()
        + crate::providers::glob_cfg_fn::f_cfg_fn()
        + crate::providers::glob_uw_fn::f_uw_fn()
        + crate::providers::glob_test_fn::f_test_fn();
    let _ = crate::providers::glob_always_const::C_ALWAYS
        + crate::providers::glob_cfg_const::C_CFG
        + crate::providers::glob_uw_const::C_UW
        + crate::providers::glob_test_const::C_TEST;
    let _ = (
        crate::providers::glob_always_unit::UAlways,
        crate::providers::glob_cfg_unit::UCfg,
        crate::providers::glob_uw_unit::UUw,
        crate::providers::glob_test_unit::UTest,
    );
    let _ = (
        crate::providers::glob_always_mod::MAlways,
        crate::providers::glob_cfg_mod::MCfg,
        crate::providers::glob_uw_mod::MUw,
        crate::providers::glob_test_mod::MTest,
    );

    let _ = crate::providers::outer_glob_always::o_always() + crate::providers::outer_alt_always::o_always();
    let _ = crate::providers::outer_inner_glob::o_inner() + crate::providers::outer_outer_alt::o_inner();
    let _ = crate::providers::outer_glob_cfg::o_cfg() + crate::providers::outer_alt_cfg::o_cfg();
    let _ = crate::providers::outer_glob_uw::o_uw()
        + crate::providers::outer_unix_uw::o_uw()
        + crate::providers::outer_win_uw::o_uw();
    let _ = crate::providers::outer_glob_test::o_test() + crate::providers::outer_alt_test::o_test();

    let _ = crate::providers::pat_outer_const::PAT_TARGET + crate::providers::pat_inner_fn::PAT_TARGET();
    let _ = crate::providers::pat_outer_const_cfg::PAT_CFG;
    #[cfg(feature = "alt")]
    let _ = crate::providers::pat_inner_fn_cfg::PAT_CFG();

    let _ = crate::providers::fn_mod_glob::fm_glob();
    let _ = crate::providers::fn_mod_imp_glob::fm_imp() + crate::providers::fn_mod_imp_alt::fm_imp();
    let _ = crate::providers::fn_mod_cfg_glob::fm_cfg() + crate::providers::fn_mod_cfg_alt::fm_cfg();
    let _ = crate::providers::fn_mod_uw_unix::fm_uw() + crate::providers::fn_mod_uw_win::fm_uw();
    let _ = crate::providers::fn_mod_test_glob::fm_test() + crate::providers::fn_mod_test_alt::fm_test();

    let _ = crate::providers::b_always_glob::b_always() + crate::providers::b_always_direct::b_always();
    let _ = crate::providers::b_cfg_glob::b_cfg() + crate::providers::b_cfg_direct::b_cfg();
    let _ = crate::providers::b_cfg_own_glob::b_cfg_own();
    #[cfg(feature = "alt")]
    let _ = crate::barrels::barrel_cfg_own::b_cfg_own();
    let _ = crate::providers::b_uw_unix::b_uw() + crate::providers::b_uw_win::b_uw();
    let _ = crate::providers::b_thru_unix::b_thru() + crate::providers::b_thru_win::b_thru();
    let _ = crate::providers::b_cfg_block_glob::b_blk() + crate::providers::b_cfg_block_alt::b_blk();

    assert_eq!(crate::outer_scope::o_always::run(), 2);
    assert_eq!(crate::outer_scope::o_inner_glob_shadows_outer_imp::run(), 1);
    assert_eq!(crate::same_scope::s_always_imp::run(), 2);
    assert_eq!(crate::same_scope::s_always_ren::run(), 2);
    assert_eq!(crate::same_scope::s_always_fn::run(), 2);
    assert_eq!(crate::fn_mod::run_fn_mod_glob(), 1);
    assert_eq!(crate::fn_mod::run_fn_mod_always_imp(), 2);
    assert_eq!(crate::outer_scope::pat_nearer_fn_hides_outer_const::run(99), 99);
    #[cfg(not(feature = "alt"))]
    {
        assert_eq!(crate::same_scope::s_cfg_imp::run(), 1);
        assert_eq!(crate::outer_scope::pat_nearer_cfg_fn_keeps_outer_const::run(30), 1);
        assert_eq!(crate::outer_scope::pat_nearer_cfg_fn_keeps_outer_const::run(99), 0);
    }
    #[cfg(feature = "alt")]
    {
        assert_eq!(crate::same_scope::s_cfg_imp::run(), 2);
        assert_eq!(crate::outer_scope::pat_nearer_cfg_fn_keeps_outer_const::run(99), 1);
    }
}
