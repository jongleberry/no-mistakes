use super::*;
use no_mistakes_core::tests::TestFramework;

#[test]
fn framework_name_includes_jest() {
    assert_eq!(framework_name(TestFramework::Jest), "jest");
}
