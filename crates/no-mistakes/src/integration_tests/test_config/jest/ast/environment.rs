use super::super::ast_extract::extract_string_array;
use super::{shared, JestRawOptions};
use crate::codebase::ts_source::{line_number, unwrap_ts_wrappers};
use crate::integration_tests::test_config::jest::JestOption;
use oxc_ast::ast::Expression;
use oxc_span::GetSpan;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

fn known<T>(value: T, path: &Path, line: u32) -> JestOption<T> {
    JestOption::Known {
        value,
        path: path.to_path_buf(),
        line,
    }
}

fn unreadable<T>(path: &Path, line: u32) -> JestOption<T> {
    JestOption::Unreadable {
        path: path.to_path_buf(),
        line,
    }
}

pub(super) fn apply_test_environment(
    value: &Expression<'_>,
    source: &str,
    path: &Path,
    options: &mut JestRawOptions,
) {
    let line = line_number(source, value.span().start) as u32;
    options.test_environment = shared::optional_string(value, source).map_or_else(
        || unreadable(path, line),
        |environment| known(environment, path, line),
    );
}

pub(super) fn apply_test_environment_options(
    value: &Expression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    scope: &super::spreads::Scope<'_>,
    options: &mut JestRawOptions,
) {
    let path = scope.path;
    let line = line_number(source, value.span().start) as u32;
    let Some(object) = shared::plain_config_object(value, bindings, &mut BTreeSet::new()) else {
        options.custom_export_conditions = unreadable(path, line);
        return;
    };
    let reassigned = shared::reassigned_program_names(scope.program);
    let devices = no_mistakes_playwright::playwright_config::DeviceNames::default();
    match shared::property_lookup_literal_deep(
        object,
        "customExportConditions",
        bindings,
        &reassigned,
        &devices,
    ) {
        shared::PropertyLookup::Missing => {
            options.custom_export_conditions = JestOption::Absent;
        }
        shared::PropertyLookup::Invalidated { start, .. }
        | shared::PropertyLookup::OpaqueSpread { start, .. } => {
            options.custom_export_conditions = unreadable(path, line_number(source, start) as u32);
        }
        shared::PropertyLookup::Value(expression) => {
            let expression = unwrap_ts_wrappers(shared::expression_value(expression, bindings));
            let line = line_number(source, expression.span().start) as u32;
            options.custom_export_conditions = extract_string_array(
                expression,
                bindings,
                source,
                "testEnvironmentOptions.customExportConditions",
            )
            .map_or_else(
                |_| unreadable(path, line),
                |conditions| known(conditions, path, line),
            );
        }
    }
}

/// An opaque object part can replace either setting. Keep resolution conservative.
pub(super) fn opaque_may_override(
    source: &str,
    start: u32,
    path: &Path,
    options: &mut JestRawOptions,
) {
    let line = line_number(source, start) as u32;
    options.test_environment = unreadable(path, line);
    options.custom_export_conditions = unreadable(path, line);
}
