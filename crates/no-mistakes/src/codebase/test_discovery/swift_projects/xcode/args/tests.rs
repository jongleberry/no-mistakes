use super::{resolve_xcode_target_args, XcodeTargetArgs};
use crate::config::v2::schema::{NoMistakesConfig, XcodeContainerConfig};
use std::path::Path;

#[test]
fn config_fallback_emits_all_matching_container_entries() {
    let mut config = NoMistakesConfig::default();
    config.tests.swift.xcode.projects = vec![
        XcodeContainerConfig {
            path: "ios/App.xcodeproj".into(),
            scheme: Some("FastScheme".into()),
            test_plan: Some("ios/Fast.xctestplan".into()),
        },
        XcodeContainerConfig {
            path: "ios/App.xcodeproj".into(),
            scheme: Some("SlowScheme".into()),
            test_plan: Some("Slow".into()),
        },
    ];
    let resolved = resolve_xcode_target_args(
        Path::new("/repo"),
        &config,
        &[],
        None,
        Some("ios/App.xcodeproj"),
        Some("BothTests"),
        None,
    );
    assert_eq!(
        resolved,
        vec![
            XcodeTargetArgs {
                scheme: Some("FastScheme".into()),
                test_plan: Some("Fast".into()),
            },
            XcodeTargetArgs {
                scheme: Some("SlowScheme".into()),
                test_plan: Some("Slow".into()),
            },
        ]
    );
}
