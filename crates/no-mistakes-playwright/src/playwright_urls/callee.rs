use crate::ast;
use oxc_ast::ast::{Argument, CallExpression};

pub fn is_candidate_url(url: &str) -> bool {
    url.starts_with('/') || url.starts_with("http://") || url.starts_with("https://")
}

/// TypeScript assertions can wrap either the method or its receiver.
pub(crate) fn helper_path(expression: &oxc_ast::ast::Expression<'_>) -> Option<String> {
    use oxc_ast::ast::Expression;
    match expression.get_inner_expression() {
        Expression::Identifier(name) => Some(name.name.to_string()),
        Expression::StaticMemberExpression(member) => {
            let mut path = helper_path(&member.object).unwrap_or_default();
            if !path.is_empty() {
                path.push('.');
            }
            path.push_str(member.property.name.as_str());
            Some(path)
        }
        _ => None,
    }
}

#[derive(Clone, Copy)]
pub(crate) struct NavigationHelper<'a> {
    pub name: &'a str,
    pub destination: Option<usize>,
}

/// Prefer an exact dotted binding over a bare method shared by several receivers.
pub(crate) fn navigation_helper<'a>(
    path: &str,
    helpers: &'a [String],
) -> Option<NavigationHelper<'a>> {
    let last = path.rsplit('.').next()?;
    helpers
        .iter()
        .filter_map(|entry| {
            let (name, destination) = entry
                .strip_suffix(']')
                .and_then(|s| s.rsplit_once('['))
                .and_then(|(name, index)| Some((name, Some(index.parse().ok()?))))
                .unwrap_or((entry.as_str(), None));
            (name == path || name == last).then_some(NavigationHelper { name, destination })
        })
        .max_by_key(|h| (h.name == path, h.destination))
}

/// An earlier spread can shift the destination, so leave it to the evaluator.
pub(crate) fn helper_arguments<'a, 'b>(
    call: &'b CallExpression<'a>,
    helper: NavigationHelper<'_>,
) -> &'b [Argument<'a>] {
    let args = call.arguments.as_slice();
    match helper.destination {
        None => args,
        Some(i)
            if i < args.len()
                && !args[..=i]
                    .iter()
                    .any(|arg| matches!(arg, Argument::SpreadElement(_))) =>
        {
            &args[i..=i]
        }
        Some(_) => &[],
    }
}

pub fn callee_has_not(callee: &Option<Vec<String>>) -> bool {
    let Some(parts) = callee else {
        return false;
    };
    parts.iter().any(|part| part == "not")
}

pub fn callee_is_member_named(callee: &oxc_ast::ast::Expression<'_>, method: &str) -> bool {
    match callee {
        oxc_ast::ast::Expression::StaticMemberExpression(member) => member.property.name == method,
        _ => false,
    }
}

pub fn callee_is_playwright_wait_for_url(callee: &oxc_ast::ast::Expression<'_>) -> bool {
    let oxc_ast::ast::Expression::StaticMemberExpression(member) = callee else {
        return false;
    };
    if member.property.name != "waitForURL" {
        return false;
    }

    ast::expression_path(&member.object).is_some_and(|path| {
        path.last()
            .is_some_and(|receiver| matches!(receiver.as_str(), "page" | "frame"))
    })
}

pub fn callee_is_page_url_to_match(callee: &oxc_ast::ast::Expression<'_>) -> bool {
    let oxc_ast::ast::Expression::StaticMemberExpression(member) = callee else {
        return false;
    };
    if member.property.name != "toMatch" {
        return false;
    }

    let Some(expect_call) = expect_call_expression(&member.object) else {
        return false;
    };
    let Some(expect_callee) = ast::expression_path(&expect_call.callee) else {
        return false;
    };
    if !matches!(
        expect_callee
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .as_slice(),
        ["expect"] | ["expect", "soft"]
    ) {
        return false;
    }

    let Some(Argument::CallExpression(url_call)) = expect_call.arguments.first() else {
        return false;
    };
    ast::expression_path(&url_call.callee).is_some_and(|path| path == ["page", "url"])
}

pub fn expect_call_expression<'a>(
    expression: &'a oxc_ast::ast::Expression<'a>,
) -> Option<&'a CallExpression<'a>> {
    match expression {
        oxc_ast::ast::Expression::CallExpression(call) => Some(call),
        oxc_ast::ast::Expression::StaticMemberExpression(member)
            if member.property.name == "not" =>
        {
            expect_call_expression(&member.object)
        }
        oxc_ast::ast::Expression::ParenthesizedExpression(parenthesized) => {
            expect_call_expression(&parenthesized.expression)
        }
        _ => None,
    }
}

/// Route coverage and flow use the same positional contract. A lone destination
/// may be relative. With multiple arguments scan for the first URL, retaining
/// uncertainty from any earlier argument that could itself be a URL.
pub(crate) enum Destination {
    Slot(usize),
    Search(usize),
    Missing,
}

pub(crate) fn destination_slot(index: Option<usize>, page_first: bool, len: usize) -> Destination {
    let start = usize::from(page_first);
    match index {
        Some(i) => Destination::Slot(i),
        None if len == start + 1 => Destination::Slot(start),
        None if len > start => Destination::Search(start),
        None => Destination::Missing,
    }
}

/// Visit possible targets until every alternative in one argument is a URL.
/// Earlier unreadable values remain candidates even when a later URL is known.
pub(crate) fn search_targets<T: Copy>(
    slots: impl IntoIterator<Item = impl IntoIterator<Item = T>>,
    classify: impl Fn(T) -> Option<bool>,
    mut record: impl FnMut(T),
) -> bool {
    for slot in slots {
        let mut found = false;
        let mut certain = true;
        for value in slot {
            match classify(value) {
                Some(true) => {
                    found = true;
                    record(value);
                }
                Some(false) => certain = false,
                None => {
                    certain = false;
                    record(value);
                }
            }
        }
        if found && certain {
            return true;
        }
    }
    false
}
