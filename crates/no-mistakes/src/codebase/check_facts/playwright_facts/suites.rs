//! Link imported suite settings after the shared file fact pass. An imported
//! middleware registration has the same call shape as Playwright's test.use.
use super::super::{CheckFileFacts, PlaywrightModuleResolution};
use crate::codebase::ts_source::FileIdMap;
use std::path::Path;
mod base;
pub(super) use base::Base;
mod bindings;
pub(in crate::codebase::check_facts) use bindings::has_options;
pub(super) use bindings::{bindings, Bindings};
use no_mistakes_playwright::playwright_urls::{computed::SuiteOptions, SuiteUse};
use no_mistakes_playwright::test_calls::{TestPolicy, TestStatus};

#[derive(Clone, PartialEq)]
enum Value {
    Test,
    Function(SuiteOptions),
    Override,
    Object(SuiteOptions),
    Other,
}

mod options;
use options::linked;
mod resolve;
use resolve::resolve;

fn unknown_usage(usage: &SuiteUse, statuses: &[TestStatus]) -> SuiteUse {
    let mut usage = usage.clone();
    usage.affected_statuses = statuses.to_vec();
    usage
}

pub(super) fn link(
    files: &mut FileIdMap<CheckFileFacts>,
    resolver: &PlaywrightModuleResolution,
    spec: &Path,
) {
    let Some(test) = files.get(spec).and_then(|f| f.playwright.as_ref()) else {
        return;
    };
    if test.suite_uses.is_empty() {
        return;
    }
    let mut overrides = Vec::new();
    let mut factory_overrides = Vec::new();
    let mut bases = Vec::new();
    let mut unknown = Vec::new();
    for usage in &test.suite_uses {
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
            continue;
        }
        let receiver = if usage.native {
            Some(Value::Test)
        } else {
            resolve(files, resolver, spec, &usage.receiver, true)
        };
        if usage.factory_receiver && receiver != Some(Value::Test) {
            continue;
        }
        if matches!(
            receiver,
            Some(Value::Other | Value::Override | Value::Object(_) | Value::Function(_))
        ) {
            continue;
        }
        let options = linked(&usage.argument, &|name| {
            resolve(files, resolver, spec, name, false)
        });
        let retain_project =
            usage.factory_receiver || !matches!(options, SuiteOptions::InitialBase(_));
        let mut warn = || {
            // An opaque native test.use cannot establish the project page.
            if usage.withheld {
                overrides.push(usage.suite_path.clone());
            }
            unknown.push(unknown_usage(usage, &affected_statuses));
        };
        match (receiver, options) {
            // An opaque call alone is no evidence that middleware sets page options.
            (_, SuiteOptions::Inherit | SuiteOptions::Nullish | SuiteOptions::False) => {}
            (None, SuiteOptions::Unknown | SuiteOptions::Unreadable(_)) if !usage.bare_import => {}
            (Some(Value::Test), SuiteOptions::Unreadable(possible)) => {
                // Keep existing planner selections without claiming coverage.
                let mut base = Base::new(
                    usage,
                    possible.and_then(|text| url::Url::parse(&text).ok()),
                    true,
                );
                base.uncertain = true;
                bases.push(base);
                unknown.push(unknown_usage(usage, &affected_statuses));
            }
            (Some(Value::Test), SuiteOptions::Replace) if usage.factory_receiver => {
                factory_overrides.push(usage.suite_path.clone());
            }
            (Some(Value::Test), SuiteOptions::Replace) => {
                if matches!(usage.argument, SuiteOptions::Imported(_)) {
                    overrides.push(usage.suite_path.clone());
                } else {
                    bases.push(Base::new(usage, None, true));
                }
            }
            (Some(Value::Test), SuiteOptions::InitialBase(base) | SuiteOptions::Base(base)) => {
                match url::Url::parse(&base) {
                    Ok(url) if matches!(url.scheme(), "https" | "http") => {
                        bases.push(Base::new(usage, Some(url), retain_project));
                    }
                    _ => warn(),
                }
            }
            _ => warn(),
        }
    }
    let test = files
        .get_mut(spec)
        .and_then(|f| f.playwright.as_mut())
        .expect("selected test");
    test.suite_bases = bases;
    test.factory_overrides = factory_overrides;
    test.suite_uses = unknown;
    test.uncertain_visits.extend(
        test.suite_uses
            .iter()
            .filter(|usage| {
                usage.affects(TestPolicy {
                    assert_conditional_tests: false,
                    allow_skipped_tests: false,
                })
            })
            .map(|u| (u.line, format!("{}.use", u.receiver))),
    );
    for variant in test.variants.values_mut() {
        std::sync::Arc::make_mut(variant).urls.retain(|url| {
            !no_mistakes_playwright::url::relative_goto(&url.value)
                || !overrides
                    .iter()
                    .any(|scope| url.suite_path.starts_with(scope))
        });
    }
}
