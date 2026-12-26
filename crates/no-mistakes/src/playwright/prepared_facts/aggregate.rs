use crate::codebase::check_facts::{CheckFileFacts, PlaywrightSettingsKey};
use crate::codebase::playwright_facts::text::AppTextTarget;
use crate::codebase::playwright_hooks::{AppSelectorOccurrencesCache, AppTextTargetsCache};
use crate::codebase::ts_source::FileIdMap;
use crate::playwright::selectors::{AppSelector, AppSelectorValue, StaticValue};
use dashmap::DashMap;
use std::collections::HashMap;
use std::sync::Arc;

pub(crate) fn playwright_aggregate_facts(
    facts: &mut FileIdMap<CheckFileFacts>,
) -> (AppSelectorOccurrencesCache, AppTextTargetsCache) {
    let static_exports = facts
        .iter()
        .filter_map(|(path, facts)| {
            facts
                .playwright_static_exports
                .as_ref()
                .map(|exports| (path.clone(), exports.clone()))
        })
        .collect::<HashMap<_, _>>();
    let mut selectors_by_settings =
        HashMap::<(PlaywrightSettingsKey, bool), Vec<AppSelector>>::new();
    let mut text_targets_by_settings = HashMap::<PlaywrightSettingsKey, Vec<AppTextTarget>>::new();
    for facts in facts.values_mut() {
        if let Some(test) = &mut facts.playwright {
            test.resolve_ids(&static_exports);
        }
        for (settings, targets) in &facts.playwright_app_text_targets {
            text_targets_by_settings
                .entry(settings.clone())
                .or_default()
                .extend(targets.iter().cloned());
        }
        for (settings, source_selectors) in &facts.playwright_app_selectors {
            let selectors = selectors_by_settings.entry(settings.clone()).or_default();
            for selector in source_selectors {
                let AppSelectorValue::Exact(selector_value) = &selector.value else {
                    selectors.push(selector.clone());
                    continue;
                };
                let resolved = |value, found: Option<StaticValue>| AppSelector {
                    file: selector.file.clone(),
                    attribute: selector.attribute.clone(),
                    value,
                    line: selector.line,
                    recovered: found.is_some(),
                    certainty: found
                        .as_ref()
                        .map(|found| found.certainty)
                        .unwrap_or_default(),
                    origin: found.and_then(|found| found.origin),
                };
                match crate::playwright::selectors::resolve_deferred_import(
                    selector_value,
                    &static_exports,
                ) {
                    Some(found) if found.values.is_empty() => {
                        let value = AppSelectorValue::Unsupported(found.raw);
                        selectors.push(resolved(value, None));
                    }
                    Some(found) => selectors.extend(found.values.into_iter().map(|value| {
                        let text = value.text.clone();
                        resolved(AppSelectorValue::Exact(text), Some(value))
                    })),
                    None => selectors.push(selector.clone()),
                }
            }
        }
    }
    let selector_cache = DashMap::new();
    for ((settings, scan_html_ids), mut selectors) in selectors_by_settings {
        selectors.sort();
        selector_cache.insert(
            (settings.clone(), scan_html_ids),
            Ok(Arc::new(selectors.clone())),
        );
        if scan_html_ids {
            selectors.retain(|selector| {
                selector.attribute != crate::playwright::selectors::HTML_ID_ATTRIBUTE
            });
            selector_cache.insert((settings, false), Ok(Arc::new(selectors)));
        }
    }
    let text_cache = DashMap::new();
    for (settings, mut targets) in text_targets_by_settings {
        targets.sort();
        targets.dedup();
        text_cache.insert(settings, Ok(Arc::new(targets)));
    }
    (selector_cache, text_cache)
}
