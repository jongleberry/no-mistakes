use super::browser_setting::BrowserSetting;
use crate::playwright_config::types::{ParsedOptions, UnreadableBrowserSetting};
use crate::url::split_origin;

// Collect and deduplicate the decisive unreadable readings of both settings.
pub fn collect_unreadable(
    pairs: [(&BrowserSetting, &BrowserSetting); 2],
) -> Vec<UnreadableBrowserSetting> {
    let mut unreadable = Vec::new();
    for (setting, root_setting) in pairs {
        if let Some(reading) = decisive_unreadable(setting, root_setting) {
            unreadable.push(reading);
        }
    }
    unreadable.sort_by(|a, b| (&a.file, a.line, a.key).cmp(&(&b.file, b.line, b.key)));
    unreadable.dedup_by(|a, b| a.file == b.file && a.line == b.line && a.key == b.key);
    unreadable
}

// The unreadable readings that decide the project's effective settings: an
// unreadable project-level value masks root, while an inheriting project
// inherits root's unreadable value. A genuinely absent setting is not
// unreadable, so it earns no warning.
pub(super) fn unreadable_settings(
    project: &ParsedOptions,
    root: &ParsedOptions,
) -> Vec<UnreadableBrowserSetting> {
    collect_unreadable([
        (&project.base_url, &root.base_url),
        (&project.test_id_attribute, &root.test_id_attribute),
    ])
}

// The provenance of the one reading that decides the outcome, mirroring
// `resolve`: a decisive project value wins, an inheriting project defers to
// root. Legacy `Override(None)` unknowns carry no provenance.
pub(crate) fn decisive_unreadable(
    setting: &BrowserSetting,
    root_setting: &BrowserSetting,
) -> Option<UnreadableBrowserSetting> {
    let decisive = match setting {
        BrowserSetting::Missing | BrowserSetting::Inherit => root_setting,
        decisive => decisive,
    };
    let mut reading = decisive
        .is_unknown()
        .then(|| decisive.unreadable())
        .flatten()?;
    // The root value that an unreadable project value hides is still an origin of
    // the app.
    match root_setting {
        BrowserSetting::Override(Some(value)) if split_origin(value).is_some() => {
            reading.written_urls.push(value.clone());
        }
        BrowserSetting::Unknown(root) => {
            reading.written_urls.extend(root.written_urls.clone());
        }
        _ => {}
    }
    reading.written_urls.sort();
    reading.written_urls.dedup();
    Some(reading)
}
