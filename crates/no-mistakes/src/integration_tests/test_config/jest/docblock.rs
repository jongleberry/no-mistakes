//! Per-test-file `@jest-environment` resolution. The docblock replaces the
//! project's `testEnvironment`; its options merge over `testEnvironmentOptions`,
//! so a project `customExportConditions` list still applies when the docblock
//! options do not replace it.
use crate::codebase::ts_source::facts::JestDocblock;
use no_mistakes_testing_engine::vitest_project_merge::{
    JestCustomExportConditions, JestEnvironmentSetting, JestEnvironmentSettings, VitestConditions,
};

pub(crate) fn environment_setting(name: &str) -> JestEnvironmentSetting {
    match name {
        "node" | "jest-environment-node" => JestEnvironmentSetting::Node,
        "jsdom" | "jest-environment-jsdom" => JestEnvironmentSetting::Jsdom,
        _ => JestEnvironmentSetting::Unknown,
    }
}

/// The docblock's own `customExportConditions` when its options are valid JSON
/// with a readable list. `Err(())` marks options Jest itself would reject:
/// invalid JSON, a non-object, or a list that is not plain strings.
pub(crate) fn docblock_conditions(raw: &str) -> Result<Option<Vec<String>>, ()> {
    let value: serde_json::Value = serde_json::from_str(raw).map_err(|_| ())?;
    let object = value.as_object().ok_or(())?;
    let Some(conditions) = object.get("customExportConditions") else {
        return Ok(None);
    };
    conditions
        .as_array()
        .ok_or(())?
        .iter()
        .map(|entry| entry.as_str().map(str::to_owned).ok_or(()))
        .collect::<Result<Vec<_>, _>>()
        .map(Some)
}

/// Environment and custom conditions of one test file under one project.
pub(crate) fn effective_conditions(
    project: &JestEnvironmentSettings,
    docblock: Option<&JestDocblock>,
) -> VitestConditions {
    let mut environment = project.environment.clone();
    let mut custom = project.custom_conditions.clone();
    if let Some(docblock) = docblock {
        // A docblock Jest could not run keeps every conditional target, even
        // when another readable list would narrow them.
        if docblock_is_invalid(docblock) {
            return unknown();
        }
        if let Some((name, _)) = &docblock.environment {
            environment = environment_setting(name);
        }
        if let Some((raw, _)) = &docblock.environment_options {
            match docblock_conditions(raw) {
                Ok(Some(list)) => custom = JestCustomExportConditions::Known(list),
                Ok(None) => {}
                Err(()) => custom = JestCustomExportConditions::Unknown,
            }
        }
    }
    resolve(&environment, &custom)
}

/// A docblock needs the export-conditions warning when its own inputs are not
/// statically readable: an unknown environment name, invalid options JSON, or
/// a repeated pragma, which Jest rejects.
pub(crate) fn docblock_is_invalid(docblock: &JestDocblock) -> bool {
    docblock.environment_repeated
        || docblock.environment_options_repeated
        || docblock
            .environment_options
            .as_ref()
            .is_some_and(|(raw, _)| docblock_conditions(raw).is_err())
        || docblock.environment.as_ref().is_some_and(|(name, _)| {
            matches!(environment_setting(name), JestEnvironmentSetting::Unknown)
        })
}

fn resolve(
    environment: &JestEnvironmentSetting,
    custom: &JestCustomExportConditions,
) -> VitestConditions {
    match custom {
        JestCustomExportConditions::Known(names) => known(names.clone()),
        JestCustomExportConditions::Unknown => unknown(),
        JestCustomExportConditions::Absent => match environment {
            JestEnvironmentSetting::Node => known(vec!["node".into(), "node-addons".into()]),
            JestEnvironmentSetting::Jsdom => known(vec!["browser".into()]),
            JestEnvironmentSetting::Unknown => unknown(),
        },
    }
}

fn known(names: Vec<String>) -> VitestConditions {
    VitestConditions {
        names,
        browser: None,
        unknown: false,
    }
}

fn unknown() -> VitestConditions {
    VitestConditions {
        names: Vec::new(),
        browser: None,
        unknown: true,
    }
}
