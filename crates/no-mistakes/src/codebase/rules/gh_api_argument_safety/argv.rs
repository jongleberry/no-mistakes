//! `gh api` argument-array protocol analyzer for JS/TS calls.

const FIELD_FLAGS: &[&str] = &["-f", "-F", "--field", "--raw-field"];
const VALUE_FLAGS: &[&str] = &[
    "-X", "--method", "-f", "-F", "--field", "--raw-field", "-q", "--jq", "-t", "--template",
    "-H", "--header", "--hostname", "--input", "--preview", "--cache",
];
const SWITCHES: &[&str] = &[
    "--paginate", "--slurp", "--silent", "--verbose", "--include", "-i", "--help", "--exit-status",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ArgToken {
    Static(String),
    Template { quasis: Vec<String> },
    Spread,
    Dynamic,
}

impl ArgToken {
    fn as_sep_string(&self) -> Option<String> {
        match self {
            Self::Static(text) => Some(text.clone()),
            Self::Template { quasis } => Some(quasis.join("\0")),
            Self::Spread | Self::Dynamic => None,
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct ArgvFindings {
    pub(super) is_gh_api: bool,
    pub(super) endpoint_query: bool,
    pub(super) missing_method: bool,
    pub(super) unanalyzable: Option<&'static str>,
}

fn unanalyzable(reason: &'static str) -> ArgvFindings {
    ArgvFindings {
        is_gh_api: true,
        unanalyzable: Some(reason),
        ..Default::default()
    }
}

pub(super) fn inspect_argv(tokens: &[ArgToken], includes_api: bool) -> ArgvFindings {
    let start = if includes_api {
        match tokens.first() {
            Some(ArgToken::Static(first)) if first == "api" => 1,
            _ => return ArgvFindings::default(),
        }
    } else {
        0
    };
    let mut endpoint: Option<String> = None;
    let (mut has_fields, mut has_method, mut method_uncertain) = (false, false, false);
    let (mut uncertain, mut has_spread, mut after_dash) = (false, false, false);
    let mut i = start;
    while i < tokens.len() {
        let token = &tokens[i];
        if matches!(token, ArgToken::Spread) {
            has_spread = true;
            uncertain = true;
            i += 1;
            continue;
        }
        let Some(text) = token.as_sep_string() else {
            if endpoint.is_none() {
                return unanalyzable("dynamic element before `gh api` endpoint leaves path unreadable");
            }
            uncertain = true;
            i += 1;
            continue;
        };
        if text == "--" && !after_dash {
            after_dash = true;
            i += 1;
            continue;
        }
        if after_dash {
            if endpoint.is_none() {
                if uncertain {
                    return unanalyzable("uncertain arguments before `gh api` endpoint");
                }
                endpoint = Some(text);
            }
            i += 1;
            continue;
        }
        if text.starts_with('-') && text.contains('\0') {
            uncertain = true;
        }
        has_fields |= is_field_flag(&text);
        if text == "-X" || text == "--method" {
            let next = tokens.get(i + 1).and_then(ArgToken::as_sep_string);
            has_method = next.as_deref().is_some_and(is_valid_method);
            method_uncertain |= next.is_none() || next.as_deref().is_some_and(|m| m.contains('\0'));
        } else if let Some(val) = inline_method(&text) {
            has_method = is_valid_method(val);
            method_uncertain |= val.contains('\0');
        }
        if VALUE_FLAGS.contains(&text.as_str()) {
            let next_tok = tokens.get(i + 1);
            let next_str = next_tok.and_then(ArgToken::as_sep_string);
            if next_str.is_none()
                && (!FIELD_FLAGS.contains(&text.as_str())
                    || next_tok.is_none()
                    || matches!(next_tok, Some(ArgToken::Spread)))
            {
                uncertain = true;
            }
            let skip_next = !matches!(text.as_str(), "-X" | "--method")
                || !next_str.as_deref().is_some_and(|v| v.starts_with('-'));
            i += 1 + usize::from(skip_next);
            continue;
        }
        if SWITCHES.contains(&text.as_str())
            || is_attached_flag(&text)
            || text.split_once('=').is_some_and(|(flag, _)| VALUE_FLAGS.contains(&flag))
        {
            i += 1;
            continue;
        }
        if text.starts_with('-') {
            uncertain = true;
        } else if endpoint.is_none() {
            if uncertain {
                return unanalyzable("uncertain arguments before `gh api` endpoint");
            }
            endpoint = Some(text);
        }
        i += 1;
    }
    let Some(text) = endpoint else {
        return ArgvFindings {
            is_gh_api: true,
            unanalyzable: has_spread.then_some("spread element inside `gh api` argument array"),
            ..Default::default()
        };
    };
    let endpoint_query = text.contains('?');
    let known_rest = !text.starts_with('\0') && text.contains('/');
    let pure_dynamic = text.contains('\0') && text.chars().all(|c| c == '\0');
    let missing_method = has_fields
        && !has_method
        && !uncertain
        && (!text.contains('\0') || known_rest)
        && text != "graphql";
    let reason = if endpoint_query || missing_method {
        None
    } else if pure_dynamic {
        Some("dynamic `gh api` endpoint path cannot be inspected statically")
    } else if has_spread {
        Some("spread element inside `gh api` argument array")
    } else if has_fields && !has_method && (method_uncertain || uncertain) {
        Some("cannot prove whether an explicit `--method` is passed with `gh api` field flags")
    } else {
        None
    };
    ArgvFindings {
        is_gh_api: true,
        endpoint_query,
        missing_method,
        unanalyzable: reason,
    }
}

fn is_field_flag(text: &str) -> bool {
    FIELD_FLAGS.contains(&text)
        || (text.len() > 2 && (text.starts_with("-f") || text.starts_with("-F")))
        || text.starts_with("--field=")
        || text.starts_with("--raw-field=")
}

fn inline_method(text: &str) -> Option<&str> {
    if let Some(rest) = text.strip_prefix("-X").filter(|r| !r.is_empty()) {
        return Some(rest.strip_prefix('=').unwrap_or(rest));
    }
    text.strip_prefix("--method=")
}

fn is_attached_flag(text: &str) -> bool {
    text.len() > 2 && matches!(&text[..2], "-f" | "-F" | "-X" | "-q" | "-H" | "-t")
}

fn is_valid_method(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|b| b.is_ascii_alphabetic())
}
