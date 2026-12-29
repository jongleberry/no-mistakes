use super::{MaskedGitHubExpressions, Text};
use crate::mask::mask_github_expressions;
use crate::shell_commands::parse_script;

#[test]
fn expression_free_script_has_no_ranges_and_preserves_underscores() {
    let original = "docker run --label my_key=my_value my_image:latest";
    let expressions = MaskedGitHubExpressions::new(original);
    assert_eq!(expressions.original(), original);
    assert!(expressions.ranges().is_empty());

    let parsed = parse_script(original).expect("parse script");
    for word in &parsed.commands[0].words {
        assert_eq!(expressions.restore(&word.value), word.text());
        assert_eq!(
            word.value.restore_masked_github_expressions(original),
            word.text()
        );
    }
}

#[test]
fn shared_metadata_restores_adjacent_separated_quoted_and_multiline_expressions() {
    let original = concat!(
        "docker run ",
        "--label \"my_prefix_${{ vars.A }}_${{ format('{0}}', vars.B) }}\" ",
        "--env \"${{ vars.C }}${{ 'it''s }}' }}\" ",
        "--name \"plain_name\" ",
        "--workdir \"/tmp/${{\n  vars.DIR\n}}\" ",
        "\"${{ 'café' }}/${{ vars.IMG }}\"\n",
        "sh -c 'docker pull \"my_repo/${{ vars.NESTED }}\"'\n",
    );
    let masked = mask_github_expressions(original).expect("closed expressions");
    let expressions = MaskedGitHubExpressions::new(original);
    assert_eq!(expressions.ranges().len(), 8);

    let parsed = parse_script(&masked).expect("parse masked script");
    let outer: Vec<String> = parsed.commands[0]
        .words
        .iter()
        .map(|word| expressions.restore(&word.value))
        .collect();
    assert_eq!(
        outer,
        vec![
            "docker",
            "run",
            "--label",
            "my_prefix_${{ vars.A }}_${{ format('{0}}', vars.B) }}",
            "--env",
            "${{ vars.C }}${{ 'it''s }}' }}",
            "--name",
            "plain_name",
            "--workdir",
            "/tmp/${{\n  vars.DIR\n}}",
            "${{ 'café' }}/${{ vars.IMG }}",
        ]
    );

    let nested: Vec<String> = parsed.commands[2]
        .words
        .iter()
        .map(|word| expressions.restore(&word.value))
        .collect();
    assert_eq!(nested, vec!["docker", "pull", "my_repo/${{ vars.NESTED }}"]);

    for command in &parsed.commands {
        for word in &command.words {
            assert_eq!(
                expressions.restore(&word.value),
                word.value.restore_masked_github_expressions(original)
            );
        }
    }
}

#[test]
fn unclosed_trailing_expression_still_restores_earlier_closed_expressions() {
    let original = "echo ${{ vars.OK }}_tail ${{ vars.UNCLOSED";
    let expressions = MaskedGitHubExpressions::new(original);
    assert_eq!(expressions.ranges().len(), 1);

    let mut masked = original.as_bytes().to_vec();
    masked[expressions.ranges()[0].clone()].fill(b'_');
    let masked = String::from_utf8(masked).expect("valid utf8");
    let whole = Text::whole(&masked);
    assert_eq!(expressions.restore(&whole), original);
    assert_eq!(whole.restore_masked_github_expressions(original), original);
}
