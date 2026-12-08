use super::{line_comment_and_block_bodies, LineCommentScanState};

fn scan(lines: &[&str], configure: impl Fn(&mut LineCommentScanState)) -> Vec<Vec<String>> {
    let mut state = LineCommentScanState::default();
    configure(&mut state);
    lines
        .iter()
        .map(|line| {
            line_comment_and_block_bodies(line, &mut state)
                .into_iter()
                .map(str::to_string)
                .collect()
        })
        .collect()
}

fn plain(lines: &[&str]) -> Vec<Vec<String>> {
    scan(lines, |_| {})
}

fn html(lines: &[&str]) -> Vec<Vec<String>> {
    scan(lines, |state| state.html_comments_anywhere = true)
}

fn bodies(expected: &[&[&str]]) -> Vec<Vec<String>> {
    expected
        .iter()
        .map(|line| line.iter().map(|body| body.to_string()).collect())
        .collect()
}

#[test]
fn block_comments_span_lines_and_end_mid_line() {
    assert_eq!(
        plain(&["/* start", "middle */ x // tail", "const a = 1 /* open"]),
        bodies(&[&[" start"], &["middle ", " tail"], &[" open"]])
    );
    assert_eq!(
        plain(&["x = 1; /* body */ y"]),
        bodies(&[&[" body "]])
    );
    assert_eq!(plain(&["a /* not a comment"]), bodies(&[&[]]));
}

#[test]
fn template_literal_braces_keep_comment_markers_inside_strings() {
    let lines = ["`a ${ {b} } // c` // real", "`${x}` // two"];
    let found = scan(&lines, |state| state.track_quotes = true);
    assert_eq!(found, bodies(&[&[" real"], &[" two"]]));
}

#[test]
fn html_comments_open_close_and_span_lines() {
    assert_eq!(
        html(&["<!-- one --> text <!-- open", "no end", "still --> done"]),
        bodies(&[&[" one ", " open"], &["no end"], &["still "]])
    );
}

#[test]
fn hash_and_dash_comments_follow_their_start_rules() {
    assert_eq!(
        plain(&["# top", "a#b", "a #b"]),
        bodies(&[&[" top"], &[], &["b"]])
    );
    let anywhere = scan(&["a#b"], |state| state.hash_comments_anywhere = true);
    assert_eq!(anywhere, bodies(&[&["b"]]));
    assert_eq!(
        plain(&["select 1 -- note", "a--b", "a -- note"]),
        bodies(&[&[" note"], &[], &[" note"]])
    );
}

#[test]
fn regex_literals_and_urls_hide_comment_markers() {
    assert_eq!(
        plain(&["const r = /a\\/b[/]c/; // c", "see http://x.y // d"]),
        bodies(&[&[" c"], &[" d"]])
    );
    assert_eq!(
        html(&["a </b> // e", "x < /y/ // f"]),
        bodies(&[&[" e"], &[" f"]])
    );
}

#[test]
fn raw_html_elements_hide_comment_markers_until_they_close() {
    assert_eq!(
        html(&["<script> // x <!-- y --> </style> </script> <!-- real -->"]),
        bodies(&[&[" real "]])
    );
    assert_eq!(
        html(&["<script/> <!-- z -->", "<script src=x/> <!-- w -->"]),
        bodies(&[&[" z "], &[" w "]])
    );
    assert_eq!(
        html(&[
            "<script",
            "type=x>",
            "<!-- hidden -->",
            "</script",
            ">",
            "<!-- ok -->",
            "<style",
            "/",
            ">",
            "<!-- shown -->",
        ]),
        bodies(&[
            &[],
            &[],
            &[],
            &[],
            &[],
            &[" ok "],
            &[],
            &[],
            &[],
            &[" shown "]
        ])
    );
}

#[test]
fn cdata_sections_hide_comment_markers_in_xml_markup() {
    let found = scan(
        &["<![CDATA[ // x ]]> // y", "<![CDATA[ a", "b // c ]]> // z"],
        |state| state.xml_markup = true,
    );
    assert_eq!(found, bodies(&[&[" y"], &[], &[" z"]]));
}
