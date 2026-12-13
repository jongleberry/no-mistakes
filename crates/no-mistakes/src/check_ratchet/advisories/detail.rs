use super::{fingerprint, BaselineSite};

pub(super) fn normalized_target<'a>(rule: &str, target: Option<&'a str>) -> &'a str {
    let Some(target) = target else {
        return "";
    };
    if rule == "postgres-no-offset" {
        if let Some(rest) = target.strip_prefix("offset#") {
            if !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_digit()) {
                return "offset";
            }
        }
    }
    target
}

pub(super) struct SiteInput<'a> {
    pub(super) rule: &'a str,
    pub(super) file: String,
    pub(super) line: Option<usize>,
    pub(super) source: &'a str,
    pub(super) message: &'a str,
    pub(super) target: Option<&'a str>,
    pub(super) import: Option<&'a str>,
    pub(super) exemption: Option<String>,
    pub(super) sql: Option<String>,
}

pub(super) fn site(input: SiteInput<'_>) -> BaselineSite {
    let source = if input.rule == crate::codebase::rules::no_empty_or_comments_only_files::RULE_ID {
        ""
    } else {
        input.source
    };
    let scope = if input.line.is_some() { "line" } else { "file" };
    let text = source.split_whitespace().collect::<Vec<_>>().join(" ");
    let target = normalized_target(input.rule, input.target);
    let import = input.import.unwrap_or("");
    BaselineSite {
        diagnostic_file: None,
        kind: format!("advisory:{}", input.rule),
        analysis_profiles: Default::default(),
        file: input.file,
        line: input.line,
        fingerprint: input
            .sql
            .unwrap_or_else(|| fingerprint([scope, text.as_str(), target, import])),
        exemption: input.exemption,
        message: Some(input.message.to_owned()),
    }
}
