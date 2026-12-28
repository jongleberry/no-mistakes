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
    Test,
    Function(SuiteOptions),
    Override,
    Object(SuiteOptions),
    Other,
}

fn resolve(
    files: &FileIdMap<CheckFileFacts>,
    resolver: &PlaywrightModuleResolution,
    spec: &Path,
    local: &str,
) -> Option<Value> {
    let mut path = spec.to_path_buf();
    let mut name = local.to_owned();
    let mut exported = false;
    let mut seen = std::collections::HashSet::new();
    while seen.insert((path.clone(), name.clone(), exported)) {
        let file = files.get(&path).filter(|f| f.parse_error.is_none())?;
        let ts = &file.ts;
        let import = |id: &str| {
            ts.imported_bindings
                .iter()
                .find(|i| !i.is_type_only && i.local == id)
        };
        let (module, next) = if exported {
            let binding = ts.exported_bindings.iter().find(|b| b.exported == name)?;
            let Some(module) = &binding.specifier else {
                name.clone_from(&binding.local);
                exported = false;
                continue;
            };
            (module, &binding.local)
        } else if let Some(i) = import(&name) {
            if let Some(Binding::Object(value)) =
                file.visits.as_ref().and_then(|v| v.bindings.get(&name))
            {
                return Some(Value::Object(value.clone()));
            }
            (&i.specifier, &i.imported)
        } else {
            match file.visits.as_ref()?.bindings.get(&name)? {
                Binding::Object(options) => return Some(Value::Object(options.clone())),
                Binding::Function(options) => return Some(Value::Function(options.clone())),
                Binding::Override => return Some(Value::Override),
                Binding::Factory(factory) => {
                    let i = import(factory)?;
                    return (i.specifier == "msw/node" && i.imported == "setupServer")
                        .then_some(Value::Other);
                }
                Binding::Local(alias) => {
                    name.clone_from(alias);
                    continue;
                }
            }
        };
        if matches!(module.as_str(), "@playwright/test" | "playwright/test") {
            return (next == "test").then_some(Value::Test);
        }
        path = resolver.support_path(module, &path)?;
        name.clone_from(next);
        exported = true;
    }
    None
}

mod options;
use options::linked;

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
        if matches!(
            receiver,
            Some(Value::Other | Value::Override | Value::Object(_) | Value::Function(_))
        ) {
            continue;
        }
        let options = linked(&usage.argument, &|name| {
            resolve(files, resolver, spec, name)
        });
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
                unknown.push(usage.clone());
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
    test.suite_uses = unknown;
    test.uncertain_visits.extend(
        test.suite_uses
            .iter()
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

pub(super) struct Base {
    pub path: Vec<u32>,
    pub url: Option<url::Url>,
    pub retain_project: bool,
    pub uncertain: bool,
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
            retain_project,
            uncertain: false,
        }
    }
}
