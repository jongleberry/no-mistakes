use super::{line_comment_start, LineCommentScanState};

fn comment_lines(source: &str) -> Vec<usize> {
    let mut state = LineCommentScanState {
        track_quotes: true,
        ..Default::default()
    };
    source
        .lines()
        .enumerate()
        .filter_map(|(index, line)| line_comment_start(line, &mut state).map(|_| index + 1))
        .collect()
}

#[test]
fn escaped_apostrophes_preserve_following_line_suppressions() {
    let workflow = include_str!("../../fixtures/comment-parser/escaped-apostrophe.yml");
    assert_eq!(comment_lines(workflow), [11]);
    let quoted = include_str!("../../fixtures/comment-parser/quoted.sh");
    assert_eq!(comment_lines(quoted), [5]);
}
