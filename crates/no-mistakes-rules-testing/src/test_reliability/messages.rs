use super::{Location, Position, Shape, PLAYWRIGHT_NO_SERIAL, TEST_NO_RETRIES};

pub fn finding_details(
    location: &Location,
    id: &str,
    max_retries: u64,
) -> Option<(&'static str, String)> {
    let shape = location.shape.at_retry_limit(max_retries);
    match shape {
        Shape::Retry(target @ "nunit.Retry", attempts) if id == TEST_NO_RETRIES => {
            let detail = match attempts {
                Some(0) => "[Retry(0)] can prevent the test from running.".to_owned(),
                Some(n) if n - 1 <= max_retries => return None,
                Some(n) => format!("[Retry({n})] allows {} retries, above the limit of {max_retries}.", n - 1),
                None => "Cannot determine the NUnit attempt count.".to_owned(),
            };
            Some((target, format!("{detail} NUnit counts the first attempt. Remove the Retry attribute to run the test once.")))
        }
        Shape::Retry(target, count) | Shape::ReplaceableRetry(target, count)
            if id == TEST_NO_RETRIES && count.is_none_or(|count| count > max_retries) =>
        {
            let proven = count.filter(|_| matches!(shape, Shape::Retry(..)));
            let count = proven.map_or_else(
                || "an unverified retry count".to_string(),
                |count| format!("a retry count of {count}"),
            );
            Some((
                target,
                format!(
                    "{target} configures {count}. Keep retries at or below {max_retries} and fix the underlying test failure."
                ),
            ))
        }
        Shape::UnreadRetry("Bun retry", Position::Test) if id == TEST_NO_RETRIES => Some((
            "unanalyzable",
            format!("Cannot determine Bun retry options. Use an unchanged local object with a numeric retry count at or below {max_retries}."),
        )),
        Shape::UnreadRetry(target, Position::Configure) if id == TEST_NO_RETRIES => Some((
            "unanalyzable",
            format!(
                "cannot determine {target}: the rule cannot read this argument to `test.describe.configure`, so a retry count above {max_retries} in it would pass unseen. Pass an object literal or a local `const`, or set `retries` after it."
            ),
        )),
        Shape::UnreadRetry(target, Position::Condition) if id == TEST_NO_RETRIES => Some((
            "unanalyzable",
            format!(
                "cannot determine {target}: a nested branch condition cannot be compared safely, so whether a retry count above {max_retries} applies cannot be proven. Assign each condition to a `const` and simplify nested conditionals."
            ),
        )),
        Shape::UnreadRetry(target, position) if id == TEST_NO_RETRIES => Some((
            "unanalyzable",
            format!(
                "cannot determine {target}: the rule cannot read this part of the config, so a retry count above {max_retries} in it would pass unseen. {}",
                unread_advice(position, location.project.is_some())
            ),
        )),
        Shape::UnreadSerial("Playwright workers") if id == PLAYWRIGHT_NO_SERIAL => Some((
            "unanalyzable",
            "cannot determine Playwright workers: the count could limit tests to one worker. Use a numeric literal or a local constant.".to_owned(),
        )),
        Shape::UnreadSerial(target) if id == PLAYWRIGHT_NO_SERIAL => Some((
            "unanalyzable",
            format!(
                "cannot determine {target}: a nested branch condition cannot be compared safely, so whether this serial setting applies cannot be proven. Assign each condition to a `const` and simplify nested conditionals."
            ),
        )),
        Shape::Serial(target) if id == PLAYWRIGHT_NO_SERIAL => Some((
            target,
            format!(
                "{target} limits test parallelism. Isolate test state and let Playwright run tests in parallel."
            ),
        )),
        Shape::ReplaceableSerial(target) if id == PLAYWRIGHT_NO_SERIAL => Some((
            target,
            format!(
                "{target} is unverified: a conditional config may replace it. Clear it in the last config, and let Playwright run tests in parallel."
            ),
        )),
        _ => None,
    }
}

fn unread_advice(position: Position, in_project: bool) -> &'static str {
    match position {
        Position::Projects | Position::Project => {
            "Write its projects as object literals in this file, or set `unanalyzable: advise`: a count outside the list does not replace one in it."
        }
        _ if in_project => {
            "Write it as an object literal in this file, or set the count after it inside that project."
        }
        _ => "Write it as an object literal in this file, or set the count after it.",
    }
}

pub fn unresolved_binding_message(relative: &str, id: &str, location: &Location) -> String {
    let binding = location.playwright_binding.as_deref().unwrap_or("test");
    if let Some(module) = &location.malformed_playwright_fixture {
        return format!(
            "{relative}:{}: cannot verify whether `{binding}` is Playwright's `test` because fixture module `{module}` could not be parsed; repair the fixture module",
            location.line
        );
    }
    if let Some((module, export)) = location
        .resolved_playwright_exports
        .first()
        .filter(|_| location.playwright_import.is_some() || location.unresolved_reason.is_none())
    {
        let reason = location
            .unresolved_reason
            .map_or_else(String::new, |reason| format!(" ({reason})"));
        return format!(
            r#"{relative}:{}: cannot verify whether imported binding `{binding}` (from `{module}` export `{export}`) is Playwright's `test`{reason}; if it is a Playwright fixture, add `{{ module: "{module}", export: "{export}" }}` to `{id}` `options.fixtures`"#,
            location.line
        );
    }
    if let Some(reason) = location.unresolved_reason {
        return format!(
            "{relative}:{}: cannot verify whether `{binding}` is Playwright's `test` ({reason}); bind it with a direct `const` chain from Playwright or suppress with `no-mistakes-disable-next-line {id}`",
            location.line
        );
    }
    let (specifier, export) = location
        .playwright_import
        .as_ref()
        .map_or(("<unknown>", "test"), |import| {
            (import.specifier.as_ref(), import.name.as_ref())
        });
    format!(
        "{relative}:{}: cannot verify whether imported binding `{binding}` (from `{specifier}` export `{export}`) is Playwright's `test`; if it is a Playwright fixture, add its repository-relative module and export to `{id}` `options.fixtures`",
        location.line
    )
}
