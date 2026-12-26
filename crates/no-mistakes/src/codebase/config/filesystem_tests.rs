use super::*;

#[test]
fn filesystem_follow_build_output_parses_bool_and_rejects_invalid_values() {
    let default_cfg = Config::from_yaml("filesystem: {}\n").unwrap();
    assert!(!default_cfg.filesystem.follow_build_output);

    let enabled_cfg = Config::from_yaml("filesystem:\n  followBuildOutput: true\n").unwrap();
    assert!(enabled_cfg.filesystem.follow_build_output);

    let cfg_path = Path::new("/repo/.no-mistakes.yml");
    let cfg_root = Path::new("/repo");
    let v2_default =
        crate::config::v2::discover::parse_v2_config_quiet(cfg_root, "filesystem: {}\n", cfg_path)
            .unwrap();
    assert!(!crate::config::v2::ConfigView::new(&v2_default).follow_build_output());
    let v2_enabled = crate::config::v2::discover::parse_v2_config_quiet(
        cfg_root,
        "filesystem:\n  followBuildOutput: true\n",
        cfg_path,
    )
    .unwrap();
    assert!(crate::config::v2::ConfigView::new(&v2_enabled).follow_build_output());

    for invalid in [
        "filesystem:\n  followBuildOutput: \"yes\"\n",
        "filesystem:\n  followBuildOutput: 1\n",
        "filesystem:\n  followBuildOutput: null\n",
        "filesystem:\n  unknownFlag: true\n",
    ] {
        assert!(
            crate::config::v2::discover::parse_v2_config_quiet(cfg_root, invalid, cfg_path)
                .is_err(),
            "expected config rejection for {invalid:?}"
        );
    }
}
