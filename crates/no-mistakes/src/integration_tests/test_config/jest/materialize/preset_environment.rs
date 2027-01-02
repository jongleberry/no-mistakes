use super::super::babel::PresetReading;
use super::super::{JestOption, JestRawOptions};
use super::MaterializeContext;
use std::path::Path;

/// A preset carries `testEnvironment` and `testEnvironmentOptions` like any
/// other key. The project's own keys win; an unreadable preset must not turn
/// into assumed Node defaults.
pub(super) fn merge(
    ctx: &MaterializeContext<'_>,
    options: &mut JestRawOptions,
    reading: Option<&PresetReading>,
) {
    let config = ctx.root.join(ctx.raw_config);
    if options.transforms.unknown_preset {
        mark_unreadable(&mut options.test_environment, &config);
        mark_unreadable(&mut options.custom_export_conditions, &config);
        return;
    }
    let Some(reading) = reading else { return };
    merge_key(&mut options.test_environment, reading, &config, |preset| {
        &preset.test_environment
    });
    merge_key(
        &mut options.custom_export_conditions,
        reading,
        &config,
        |preset| &preset.custom_export_conditions,
    );
}

fn mark_unreadable<T>(key: &mut JestOption<T>, config: &Path) {
    if key.is_inherit() {
        *key = JestOption::Unreadable {
            path: config.to_path_buf(),
            line: 1,
        };
    }
}

fn merge_key<T: Clone>(
    key: &mut JestOption<T>,
    reading: &PresetReading,
    config: &Path,
    preset_key: impl FnOnce(&JestRawOptions) -> &JestOption<T>,
) {
    use super::super::JestOption::{Absent, Inherit, Unreadable};
    if !key.is_inherit() {
        return;
    }
    let merged = match reading {
        // The preset file or package is missing: its environment settings are
        // unknown, so an inherited key cannot fall back to Node defaults.
        PresetReading::Unreadable { path } => Unreadable {
            path: path.clone(),
            line: 1,
        },
        PresetReading::Unresolved { .. } => Unreadable {
            path: config.to_path_buf(),
            line: 1,
        },
        PresetReading::Parsed { path, preset } => match preset_key(preset) {
            Inherit => {
                // A nested preset chain or a partly read object can carry the
                // key further down; without one, the key stays open.
                if preset.transforms.preset.is_some()
                    || preset.transforms.unknown_preset
                    || preset.partly_read
                {
                    Unreadable {
                        path: path.clone(),
                        line: 1,
                    }
                } else {
                    return;
                }
            }
            Absent => Absent,
            // The preset parse already points known and unreadable values at
            // their written line inside the preset file.
            value => value.clone(),
        },
    };
    *key = merged;
}
