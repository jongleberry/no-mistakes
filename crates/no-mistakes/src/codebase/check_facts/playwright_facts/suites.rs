//! Link imported suite settings after the shared file fact pass. An imported
//! middleware registration has the same call shape as Playwright's test.use.
use super::super::{CheckFileFacts, PlaywrightModuleResolution};
use crate::codebase::ts_source::FileIdMap;
use std::path::Path;
mod bindings;
use bindings::Binding;
pub(super) use bindings::{bindings, Bindings};
use no_mistakes_playwright::playwright_urls::computed::SuiteOptions;

#[derive(Clone, PartialEq)]
enum Value {
    Test,
    Function(SuiteOptions),
    Override,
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
            (&i.specifier, &i.imported)
        } else {
            match file.visits.as_ref()?.bindings.get(&name)? {
                Binding::Function(options) => return Some(Value::Function(options.clone())),
                Binding::Object(overrides) => {
                    return Some(if *overrides {
                        Value::Override
                    } else {
                        Value::Other
                    })
                }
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

fn linked(argument: &SuiteOptions, lookup: &impl Fn(&str) -> Option<Value>) -> SuiteOptions {
    match argument {
        SuiteOptions::Imported(name) => match lookup(name) {
            Some(Value::Other | Value::Function(_)) => SuiteOptions::Inherit,
            Some(Value::Override) => SuiteOptions::Replace,
            _ => SuiteOptions::Unknown,
        },
        SuiteOptions::Factory(name) => match lookup(name) {
            Some(Value::Function(options)) => options,
            _ => SuiteOptions::Unknown,
        },
        SuiteOptions::Fallback(left, right, or) => match linked(left, lookup) {
            SuiteOptions::Nullish => linked(right, lookup),
            SuiteOptions::False if *or => linked(right, lookup),
            value => value,
        },
        SuiteOptions::Combined { parts, conditional } => {
            let mut result = SuiteOptions::Inherit;
            for part in parts {
                match linked(part, lookup) {
                    SuiteOptions::Inherit | SuiteOptions::Nullish | SuiteOptions::False => {}
                    SuiteOptions::Unknown if result == SuiteOptions::Inherit => {
                        result = SuiteOptions::Unknown;
                    }
                    SuiteOptions::Unknown if result == SuiteOptions::Unknown => {}
                    _ if *conditional => return SuiteOptions::Ambiguous,
                    SuiteOptions::Replace => return SuiteOptions::Replace,
                    SuiteOptions::Base(base) if result == SuiteOptions::Inherit => {
                        result = SuiteOptions::Base(base);
                    }
                    _ => result = SuiteOptions::Ambiguous,
                }
            }
            result
        }
        options => options.clone(),
    }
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
            Some(Value::Other | Value::Override | Value::Function(_))
        ) {
            continue;
        }
        let options = linked(&usage.argument, &|name| {
            resolve(files, resolver, spec, name)
        });
        match (receiver, options) {
            // An opaque call alone is no evidence that middleware sets page options.
            (_, SuiteOptions::Inherit | SuiteOptions::Nullish | SuiteOptions::False) => {}
            (None, SuiteOptions::Unknown) if !usage.bare_import => {}
            (Some(Value::Test), SuiteOptions::Replace) => {
                if matches!(usage.argument, SuiteOptions::Imported(_)) {
                    overrides.push(usage.suite_path.clone());
                } else {
                    bases.push((usage.suite_path.clone(), None));
                }
            }
            (Some(Value::Test), SuiteOptions::Base(base)) => match url::Url::parse(&base) {
                Ok(url) if matches!(url.scheme(), "https" | "http") => {
                    bases.push((usage.suite_path.clone(), Some(url)));
                }
                _ => unknown.push(usage.clone()),
            },
            _ => unknown.push(usage.clone()),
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
