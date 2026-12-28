//! Link imported suite settings after the shared file fact pass. An imported
//! middleware registration has the same call shape as Playwright's test.use.
use super::super::{CheckFileFacts, PlaywrightModuleResolution};
use crate::codebase::ts_source::FileIdMap;
use std::path::Path;
mod bindings;
pub(in crate::codebase::check_facts) use bindings::has_factory_declaration;
use bindings::Binding;
pub(super) use bindings::{bindings, Bindings};
mod options;
use no_mistakes_playwright::playwright_urls::computed::SuiteOptions;
use options::{linked, Value};

fn resolve(
    files: &FileIdMap<CheckFileFacts>,
    resolver: &PlaywrightModuleResolution,
    spec: &Path,
    local: &str,
    receiver: bool,
) -> Option<Value> {
    let mut path = spec.to_path_buf();
    let mut name = local.to_owned();
    let mut exported = false;
    let mut called = false;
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
                // A call must lead to a Playwright test. Neither the producer
                // nor a returned object proves what the imported receiver does.
                Binding::Function(_) | Binding::Object(_) if called => return None,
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
                    if i.specifier == "msw/node" && i.imported == "setupServer" {
                        return Some(Value::Other);
                    }
                    // Only follow a call to prove a Playwright receiver. Settings
                    // and callees built by another factory remain uncertain.
                    if !receiver {
                        return None;
                    }
                    called = true;
                    name.clone_from(factory);
                    continue;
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
        if !test.variants.values().any(|v| {
            v.urls.iter().any(|url| {
                url.suite_path.starts_with(&usage.suite_path)
                    && no_mistakes_playwright::url::relative_goto(&url.value)
            })
        }) {
            continue;
        }
        let receiver = resolve(files, resolver, spec, &usage.receiver, true);
        // An imported factory alone cannot establish that .use belongs to Playwright.
        if usage.factory_receiver && receiver != Some(Value::Test) {
            continue;
        }
        if matches!(
            receiver,
            Some(Value::Other | Value::Override | Value::Function(_))
        ) {
            continue;
        }
        let options = linked(&usage.argument, &|name| {
            resolve(files, resolver, spec, name, false)
        });
        match (receiver, options) {
            // An opaque call alone is no evidence that middleware sets page options.
            (_, SuiteOptions::Inherit | SuiteOptions::Nullish | SuiteOptions::False) => {}
            (None, SuiteOptions::Unknown) if !usage.bare_import => {}
            (Some(Value::Test), SuiteOptions::Replace) if usage.factory_receiver => {
                factory_overrides.push(usage.suite_path.clone());
            }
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
    test.factory_overrides = factory_overrides;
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
