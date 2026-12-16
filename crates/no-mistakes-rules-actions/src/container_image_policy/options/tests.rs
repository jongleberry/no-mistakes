use super::*;

#[test]
fn repository_relative_image_globs_accept_dot_slash() {
    let opts = compile(Options {
        allowed_registries: vec!["ghcr.io".to_owned()],
        dockerfile_globs: vec!["./docker/Dockerfile".to_owned()],
        exclude_paths: vec!["./docker/vendor/**".to_owned()],
        ..Options::default()
    })
    .unwrap();
    assert!(opts.dockerfile_globs.is_match("docker/Dockerfile"));
    assert!(!opts.dockerfile_globs.is_match("nested/docker/Dockerfile"));
    assert!(opts.exclude_paths.is_match("docker/vendor/Dockerfile"));
}

#[test]
fn dockerfile_globs_keep_whitespace_and_leading_punctuation_literal() {
    let opts = compile(Options {
        allowed_registries: vec!["ghcr.io".to_owned()],
        dockerfile_globs: vec![
            "Dockerfile ".to_owned(),
            "!missing/**/Dockerfile".to_owned(),
        ],
        ..Options::default()
    })
    .unwrap();
    assert!(opts.dockerfile_globs.is_match("Dockerfile "));
    assert!(!opts.dockerfile_globs.is_match("Dockerfile"));
    assert!(opts.dockerfile_globs.is_match("!missing/nested/Dockerfile"));
    assert!(!opts.dockerfile_globs.is_match("missing/nested/Dockerfile"));
}
