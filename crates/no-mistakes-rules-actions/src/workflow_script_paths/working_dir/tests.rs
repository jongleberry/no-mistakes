use super::parse_working_dir;
use crate::workflow_script_paths::scripts::WorkingDir;
use serde_yaml::Value;

#[test]
fn parses_working_directory_values() {
    assert_eq!(
        parse_working_dir(&Value::Null),
        WorkingDir::Known(String::new())
    );
    assert_eq!(
        parse_working_dir(&Value::String("./scripts/".to_string())),
        WorkingDir::Known("scripts".to_string())
    );
    assert_eq!(
        parse_working_dir(&Value::String("${{ inputs.dir }}".to_string())),
        WorkingDir::Dynamic("${{ inputs.dir }}".to_string())
    );
    assert_eq!(
        parse_working_dir(&Value::String("$WORK_DIR".to_string())),
        WorkingDir::Dynamic("$WORK_DIR".to_string())
    );
    assert_eq!(
        parse_working_dir(&Value::String("../outside".to_string())),
        WorkingDir::OutsideRepo
    );
    assert_eq!(
        parse_working_dir(&Value::Number(42.into())),
        WorkingDir::Dynamic("non-string".to_string())
    );
}
