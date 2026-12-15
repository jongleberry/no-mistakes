use super::{launches, matched, AnalyzerCommand, ArgumentValue, OptionsSlot, Token};
use serde_json::Value;

fn invocation(values: &[ArgumentValue], shell: bool) -> Option<super::Invocation> {
    launches(values, shell).into_iter().next()
}

fn analyzer() -> AnalyzerCommand {
    AnalyzerCommand {
        command: "widget-audit".to_string(),
        args: vec!["check".to_string()],
    }
}

pub(super) fn known(text: &str) -> ArgumentValue {
    ArgumentValue::Scalar(Value::String(text.to_string()))
}

pub(super) fn argv(items: &[&str]) -> ArgumentValue {
    ArgumentValue::Array(items.iter().copied().map(known).collect())
}

pub(super) fn shell_flag(value: bool) -> ArgumentValue {
    let mut fields = no_mistakes_ts_facts::fx::FxHashMap::default();
    fields.insert(
        "shell".to_string(),
        ArgumentValue::Scalar(Value::Bool(value)),
    );
    ArgumentValue::Object(fields)
}

fn launch(values: Vec<ArgumentValue>, shell: bool) -> String {
    launches(&values, shell)
        .iter()
        .find_map(|parsed| matched(parsed, &[analyzer()]))
        .unwrap_or_default()
}

pub(super) fn matched_dir(text: &str) -> Option<String> {
    launches(&[known(text)], true)
        .into_iter()
        .find(|parsed| matched(parsed, &[analyzer()]).is_some())
        .and_then(|parsed| first_shell_dir(&parsed).map(str::to_owned))
}

fn first_shell_dir(parsed: &super::Invocation) -> Option<&str> {
    parsed.shell_dirs.as_ref()?.first()?.as_deref()
}

pub(super) fn matched_text(text: &str) -> String {
    launch(vec![known(text)], true)
}

pub(super) fn assert_matched(text: &str) {
    assert_eq!(matched_text(text), "widget-audit check");
}

#[test]
fn shell_strings_split_on_whitespace() {
    let command = known("pnpm  exec\twidget-audit check");
    assert_eq!(launch(vec![command.clone()], true), "widget-audit check");
    let parsed = invocation(std::slice::from_ref(&command), true).unwrap();
    assert!(matches!(parsed.options, OptionsSlot::Absent));
    assert!(matches!(parsed.executable, Token::Known(ref text) if text == "pnpm"));

    let with_options = invocation(&[command, shell_flag(true)], true).unwrap();
    assert!(matches!(with_options.options, OptionsSlot::Object(1)));
    assert_eq!(
        matched(&with_options, &[analyzer()]).as_deref(),
        Some("widget-audit check")
    );

    let callback = invocation(
        &[
            known("pnpm exec widget-audit check"),
            ArgumentValue::Unknown,
        ],
        true,
    )
    .unwrap();
    assert!(matches!(callback.options, OptionsSlot::Unknown));
    assert!(matched(&callback, &[analyzer()]).is_some());

    assert!(launch(vec![known("pnpm exec widget-audit check")], false).is_empty());
    assert!(launch(vec![known("pnpm exec other-audit check")], true).is_empty());
    assert!(launch(vec![known("pnpm exec widget-audit list")], true).is_empty());
    assert!(launch(vec![known("")], true).is_empty());
    assert!(launch(vec![ArgumentValue::Unknown], true).is_empty());
    assert_eq!(
        launch(
            vec![
                known("pnpm"),
                argv(&["exec", "widget-audit", "check"]),
                shell_flag(true)
            ],
            false
        ),
        "widget-audit check"
    );
}

#[test]
fn shell_prefixes_are_removed_before_the_executable() {
    assert_eq!(
        launch(vec![known("ITEM=1 widget-audit check")], true),
        "widget-audit check"
    );
    assert_eq!(
        launch(vec![known("_ITEM=1 widget-audit check")], true),
        "widget-audit check"
    );
    assert_eq!(
        launch(vec![known("cd widgets && widget-audit check")], true),
        "widget-audit check"
    );
    assert_eq!(
        launch(
            vec![known(
                "cd widgets && ITEM=1 cd items && pnpm exec widget-audit check"
            )],
            true
        ),
        "widget-audit check"
    );
    assert!(launch(vec![known("cd widgets &&")], true).is_empty());
    assert!(launch(vec![known("ITEM=1")], true).is_empty());
    assert!(launch(vec![known("2=1 widget-audit check")], true).is_empty());
    assert!(launch(vec![known("ITEM-COUNT=1 widget-audit check")], true).is_empty());
    assert!(launch(vec![known("cd widgets widget-audit check")], true).is_empty());
    assert!(launch(
        vec![known("ITEM=\"placeholder widget-audit check extra\"")],
        true
    )
    .is_empty());
}

#[test]
fn quoted_arguments_match_on_static_text() {
    assert_matched("widget-audit check --label 'nightly'");
    assert_matched("widget-audit check --label \"nightly\"");
    let parsed = invocation(&[known("widget-audit check --label 'nightly'")], true).unwrap();
    assert!(matches!(parsed.argv.last(), Some(Token::Known(text)) if text == "nightly"));
    let quoted_dir = invocation(
        &[known(
            "cd \"widgets\" && widget-audit check --label 'nightly'",
        )],
        true,
    )
    .unwrap();
    assert_eq!(
        matched(&quoted_dir, &[analyzer()]).as_deref(),
        Some("widget-audit check")
    );
    assert_eq!(first_shell_dir(&quoted_dir), Some("widgets"));
    let literal = invocation(&[known("widget-audit check --label '$item'")], true).unwrap();
    assert_eq!(
        matched(&literal, &[analyzer()]).as_deref(),
        Some("widget-audit check")
    );
    assert!(matches!(literal.argv.last(), Some(Token::Known(text)) if text == "$item"));
    assert_matched("widget-audit check --label '`item`'");
    assert_matched("ITEM='$item' widget-audit check");
    assert!(matched_text("'ITEM=$item' widget-audit check").is_empty());
    let quoted_operator = invocation(&[known("cd \"&&\" && widget-audit check")], true).unwrap();
    assert_eq!(
        matched(&quoted_operator, &[analyzer()]).as_deref(),
        Some("widget-audit check")
    );
    assert_eq!(first_shell_dir(&quoted_operator), Some("&&"));
    let quoted_cd = invocation(&[known("\"cd\" widgets && widget-audit check")], true).unwrap();
    assert_eq!(
        matched(&quoted_cd, &[analyzer()]).as_deref(),
        Some("widget-audit check")
    );
    assert_eq!(first_shell_dir(&quoted_cd), Some("widgets"));
    let partial_cd = invocation(&[known("c''d widgets && widget-audit check")], true).unwrap();
    assert_eq!(
        matched(&partial_cd, &[analyzer()]).as_deref(),
        Some("widget-audit check")
    );
    assert_eq!(first_shell_dir(&partial_cd), Some("widgets"));
    assert!(matched_text("\"cd\" widgets \"&&\" widget-audit check").is_empty());
    assert!(matched_text("widget-audit check --label 'nightly").is_empty());
    assert!(matched_text("widget-audit check --label 'ni\\ghtly'").is_empty());
    assert!(matched_text("widget-audit check --label \"$item\"").is_empty());
    assert!(matched_text("widget-audit check --label \"`item`\"").is_empty());
    assert!(matched_text("widget-audit check $item --label 'nightly'").is_empty());
    assert!(matched_text("ITEM=\"$item\" widget-audit check").is_empty());
    assert!(matched_text("cd widgets \"&&\" widget-audit check").is_empty());
}
