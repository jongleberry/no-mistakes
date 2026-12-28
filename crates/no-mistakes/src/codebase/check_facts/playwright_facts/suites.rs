//! Link imported suite settings after the shared file fact pass. An imported
//! middleware registration has the same call shape as Playwright's test.use.
use super::super::{CheckFileFacts, PlaywrightModuleResolution};
use crate::codebase::ts_source::FileIdMap;
use std::path::Path;
mod bindings;
pub(in crate::codebase::check_facts) use bindings::has_options;
use bindings::Binding;
pub(super) use bindings::{bindings, Bindings};
use no_mistakes_playwright::playwright_urls::computed::SuiteOptions;

#[derive(Clone, PartialEq)]
enum Value {
    Test(SuiteOptions),
    UnknownTest,
    Function(SuiteOptions),
    Override,
    Object(SuiteOptions),
    Other,
}

mod resolve;
use resolve::{inherit, resolve};
mod options;
use options::linked;
mod apply;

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
    let lookup = |name: &str| resolve(files, resolver, spec, name);
    let mut overrides = Vec::new();
    let mut bases = Vec::new();
    let mut unknown = Vec::new();
    for usage in &test.suite_uses {
        if !test.variants.values().any(|v| {
            v.urls.iter().any(|url| {
                url.suite_path.starts_with(&usage.suite_path)
                    && no_mistakes_playwright::url::relative_goto(&url.value)
            })
        }) {
            continue;
        }
        let receiver = resolve(files, resolver, spec, &usage.receiver);
        if usage.registration {
            apply::registration(
                usage,
                receiver,
                apply::definite_override(test, usage, &lookup),
                &mut bases,
                &mut overrides,
                &mut unknown,
            );
            continue;
        }
        if usage.static_options && receiver.is_none() {
            overrides.push(usage.suite_path.clone());
            continue;
        }
        if matches!(
            receiver,
            Some(Value::Other | Value::Override | Value::Object(_) | Value::Function(_))
        ) {
            continue;
        }
        let options = linked(&usage.argument, &lookup);
        if usage.conditional {
            if let SuiteOptions::InitialBase(base) | SuiteOptions::Base(base) = &options {
                apply::conditional(usage, &receiver, base, &mut bases, &mut unknown);
                continue;
            }
        }
        let retain_project = !matches!(options, SuiteOptions::InitialBase(_));
        let mut warn = || {
            // An opaque native test.use cannot establish the project page.
            if usage.withheld {
                overrides.push(usage.suite_path.clone());
            }
            unknown.push(usage.clone());
        };
        match (receiver, options) {
            // An opaque call alone is no evidence that middleware sets page options.
            (receiver, SuiteOptions::Inherit | SuiteOptions::Nullish | SuiteOptions::False)
                if !matches!(receiver, Some(Value::UnknownTest)) => {}
            (None, SuiteOptions::Unknown | SuiteOptions::Unreadable(_)) if !usage.bare_import => {}
            (Some(Value::Test(_)), SuiteOptions::Unreadable(possible)) => {
                // Keep existing planner selections without claiming coverage,
                // and add every readable destination an uncertain object may use.
                let mut project = Base::new(usage, None, true);
                project.uncertain = true;
                bases.push(project);
                for text in possible {
                    if let Ok(url) = url::Url::parse(&text) {
                        let mut base = Base::new(usage, Some(url), true);
                        base.uncertain = true;
                        bases.push(base);
                    }
                }
                unknown.push(usage.clone());
            }
            (Some(Value::Test(_)), SuiteOptions::Replace) => {
                if matches!(usage.argument, SuiteOptions::Imported(_)) {
                    overrides.push(usage.suite_path.clone());
                } else {
                    bases.push(Base::new(usage, None, true));
                }
            }
            (
                Some(Value::Test(_)),
                SuiteOptions::Unknown | SuiteOptions::UnknownBase | SuiteOptions::Ambiguous,
            ) => {
                apply::opaque(usage, &mut bases, &mut unknown);
            }
            (Some(Value::Test(_)), SuiteOptions::InitialBase(base) | SuiteOptions::Base(base)) => {
                match http_base(&base) {
                    Some(url) => {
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
    test.suite_uses = unknown;
    test.uncertain_visits
        .extend(test.suite_uses.iter().map(|u| (u.line, u.label())));
    for variant in test.variants.values_mut() {
        std::sync::Arc::make_mut(variant).urls.retain(|url| {
            !no_mistakes_playwright::url::relative_goto(&url.value)
                || !overrides
                    .iter()
                    .any(|scope| url.suite_path.starts_with(scope))
        });
    }
}

fn http_base(text: &str) -> Option<url::Url> {
    url::Url::parse(text)
        .ok()
        .filter(|url| matches!(url.scheme(), "https" | "http"))
}

pub(super) struct Base {
    pub path: Vec<u32>,
    pub url: Option<url::Url>,
    pub registration: bool,
    pub uncertain: bool,
    pub retain_project: bool,
}

impl Base {
    fn new(
        usage: &no_mistakes_playwright::playwright_urls::SuiteUse,
        url: Option<url::Url>,
        retain_project: bool,
    ) -> Self {
        Self {
            path: usage.suite_path.clone(),
            url,
            registration: usage.registration,
            uncertain: false,
            retain_project: retain_project && !usage.static_options && !usage.registration,
        }
    }
}

use no_mistakes_playwright::playwright_urls::SuiteUse;
