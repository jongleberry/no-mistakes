use super::super::PlaywrightTestFacts;
use super::options::linked;
use super::{http_base, Base, SuiteUse, Value};
use no_mistakes_playwright::playwright_urls::computed::SuiteOptions;

pub(super) fn affected_usage(test: &PlaywrightTestFacts, usage: &SuiteUse) -> Option<SuiteUse> {
    let mut affected_statuses: Vec<_> = test
        .variants
        .values()
        .flat_map(|variant| variant.urls.iter())
        .filter(|url| {
            url.suite_path.starts_with(&usage.suite_path)
                && no_mistakes_playwright::url::relative_goto(&url.value)
        })
        .map(|url| url.status)
        .collect();
    affected_statuses.sort_unstable();
    affected_statuses.dedup();
    if affected_statuses.is_empty() {
        return None;
    }
    let mut usage = usage.clone();
    usage.affected_statuses = affected_statuses;
    Some(usage)
}

pub(super) fn registration(
    usage: &SuiteUse,
    receiver: Option<Value>,
    overridden: bool,
    bases: &mut Vec<Base>,
    overrides: &mut Vec<Vec<u32>>,
    unknown: &mut Vec<SuiteUse>,
) {
    match receiver {
        Some(Value::Test(resolution)) => match resolution.effective {
            SuiteOptions::Inherit => {}
            SuiteOptions::Unreadable(possible) => {
                unreadable(usage, possible, false, bases);
                unknown.push(usage.clone());
            }
            SuiteOptions::UnknownBase if overridden => {}
            SuiteOptions::Base(ref base) if http_base(base).is_some() => {
                bases.push(Base::new(usage, http_base(base), false));
            }
            _ => {
                overrides.push(usage.suite_path.clone());
                unknown.push(usage.clone());
            }
        },
        other => {
            overrides.push(usage.suite_path.clone());
            if matches!(other, None | Some(Value::UnknownTest)) {
                unknown.push(usage.clone());
            }
        }
    }
}

pub(super) fn definite_override(
    test: &PlaywrightTestFacts,
    usage: &SuiteUse,
    lookup: &impl Fn(&str) -> Option<Value>,
) -> bool {
    test.suite_uses.iter().any(|candidate| {
        !candidate.registration
            && !candidate.conditional
            && candidate.receiver == usage.receiver
            && usage.suite_path.starts_with(&candidate.suite_path)
            && match linked(&candidate.argument, lookup) {
                SuiteOptions::InitialBase(base) | SuiteOptions::Base(base) => {
                    http_base(&base).is_some()
                }
                _ => false,
            }
    })
}

// Preserve planner candidates without claiming coverage for unreadable options.
pub(super) fn unreadable(
    usage: &SuiteUse,
    possible: Vec<String>,
    optional_base: bool,
    bases: &mut Vec<Base>,
) {
    let mut project = Base::new(usage, None, true);
    // Even a static choice can leave the project base in effect.
    project.retain_project |= optional_base;
    project.uncertain = true;
    bases.push(project);
    for text in possible {
        if let Ok(url) = url::Url::parse(&text) {
            let mut base = Base::new(usage, Some(url), true);
            base.uncertain = true;
            bases.push(base);
        }
    }
}

pub(super) fn opaque(usage: &SuiteUse, bases: &mut Vec<Base>, unknown: &mut Vec<SuiteUse>) {
    uncertain(usage, true, None, bases);
    unknown.push(usage.clone());
}

pub(super) fn conditional(
    usage: &SuiteUse,
    receiver: &Option<Value>,
    base: &str,
    bases: &mut Vec<Base>,
    unknown: &mut Vec<SuiteUse>,
) {
    let inherited = match receiver {
        Some(Value::Test(resolution)) => match &resolution.effective {
            SuiteOptions::InitialBase(base) | SuiteOptions::Base(base) => http_base(base),
            _ => None,
        },
        _ => None,
    };
    uncertain(usage, inherited.is_none(), inherited, bases);
    uncertain(usage, false, http_base(base), bases);
    unknown.push(usage.clone());
}

fn uncertain(usage: &SuiteUse, retain_project: bool, url: Option<url::Url>, bases: &mut Vec<Base>) {
    let mut base = Base::new(usage, url, false);
    base.uncertain = true;
    base.retain_project = retain_project;
    bases.push(base);
}
