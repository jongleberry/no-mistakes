// no-mistakes-disable-file test-correspondence: exercises tee writes through the shell parser pipeline
use crate::shell_commands::parse_script;

fn write_shape(script: &str) -> Vec<(Vec<String>, bool)> {
    parse_script(script)
        .expect(script)
        .env_writes
        .into_iter()
        .map(|write| (write.names, write.unknown))
        .collect()
}

#[test]
fn literal_tee_environment_writes_record_assignment_names() {
    for pipeline in [
        "echo 'IMAGE=redis:tee' | tee -a \"$GITHUB_ENV\"",
        "echo 'IMAGE=redis:tee' | cat | tee -a \"$GITHUB_ENV\"",
        "echo 'IMAGE=redis:tee' | tee -- \"$GITHUB_ENV\"",
        "echo 'IMAGE=redis:tee' | tee -a \"$TARGET\"",
    ] {
        assert_eq!(
            write_shape(pipeline),
            vec![(vec!["IMAGE".to_owned()], false)],
            "{pipeline}"
        );
    }
}

#[test]
fn unread_or_transformed_tee_input_is_an_unknown_environment_write() {
    for pipeline in [
        "printf \"$FORMAT\" | tee -a \"$GITHUB_ENV\"",
        "cat image.env | tee -a \"$GITHUB_ENV\"",
        "echo 'IMAGE=redis:tee' | sed 's/redis/unknown/' | tee -a \"$GITHUB_ENV\"",
    ] {
        assert_eq!(
            write_shape(pipeline),
            vec![(Vec::new(), true)],
            "{pipeline}"
        );
    }
}

#[test]
fn ordinary_file_tee_writes_are_not_environment_writes() {
    assert!(write_shape("echo 'IMAGE=redis:tee' | tee -a build.log").is_empty());
    assert!(write_shape("echo 'IMAGE=redis:tee' | cat").is_empty());
    assert!(write_shape("echo 'IMAGE=redis:tee' | cat >build.log").is_empty());
}
