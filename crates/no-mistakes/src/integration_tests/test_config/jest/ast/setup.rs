use super::{
    extract_setup_list, extract_single_setup, BTreeMap, Expression, JestRawOptions,
    VitestSetupField,
};
use crate::integration_tests::types::VitestSetupDependency;
use std::path::Path;

/// One unread dependency for each setup option that `key` names, or for all without a key.
pub(super) fn unread(
    key: Option<&str>,
    source: &str,
    value: &Expression<'_>,
    path: &Path,
    line: u32,
) -> Vec<VitestSetupDependency> {
    use VitestSetupField::{GlobalSetup, GlobalTeardown, SetupFiles, SetupFilesAfterEnv};
    [SetupFiles, SetupFilesAfterEnv, GlobalSetup, GlobalTeardown]
        .into_iter()
        .filter(|field| key.is_none_or(|key| key == field.as_str()))
        .map(|field| super::super::ast_extract::dynamic_setup(field, source, value, path, line))
        .collect()
}

pub(super) fn add(
    options: &mut JestRawOptions,
    setups: impl IntoIterator<Item = VitestSetupDependency>,
) {
    use VitestSetupField::{GlobalSetup, GlobalTeardown};
    for setup in setups {
        match setup.field {
            GlobalSetup | GlobalTeardown => options.global_setup.push(setup),
            _ => options.setup_files.push(setup),
        }
    }
}

pub(super) fn replace(
    key: &str,
    value: &Expression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    path: &Path,
    options: &mut JestRawOptions,
) {
    options.setup_files.retain(|dep| dep.field.as_str() != key);
    options.global_setup.retain(|dep| dep.field.as_str() != key);
    let field = match key {
        "setupFiles" => VitestSetupField::SetupFiles,
        "setupFilesAfterEnv" => VitestSetupField::SetupFilesAfterEnv,
        "globalSetup" => VitestSetupField::GlobalSetup,
        "globalTeardown" => VitestSetupField::GlobalTeardown,
        _ => unreachable!(),
    };
    options.explicit_setup_fields.insert(field);
    match key {
        "setupFiles" | "setupFilesAfterEnv" => {
            options.setup_files.extend(extract_setup_list(
                value,
                bindings,
                source,
                path,
                if key == "setupFilesAfterEnv" {
                    VitestSetupField::SetupFilesAfterEnv
                } else {
                    VitestSetupField::SetupFiles
                },
            ));
        }
        "globalSetup" | "globalTeardown" => {
            if let Some(dep) = extract_single_setup(
                value,
                source,
                path,
                if key == "globalTeardown" {
                    VitestSetupField::GlobalTeardown
                } else {
                    VitestSetupField::GlobalSetup
                },
            ) {
                options.global_setup.push(dep);
            }
        }
        _ => unreachable!(),
    }
}

pub(super) fn spread(
    spread: &oxc_ast::ast::SpreadElement<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    scope: &super::Scope<'_>,
    options: &mut JestRawOptions,
) {
    if scope.callback {
        factory_input(&spread.argument, bindings, source, scope.path, options);
    }
    unread_spread(spread, source, scope.path, options);
}

pub(super) fn unread_spread(
    spread: &oxc_ast::ast::SpreadElement<'_>,
    source: &str,
    path: &Path,
    options: &mut JestRawOptions,
) {
    let line = super::line_number(source, spread.span.start) as u32;
    add(options, unread(None, source, &spread.argument, path, line));
}

/// Keep setup inputs as candidates even when the factory adds its own modules.
pub(super) fn factory_input(
    value: &Expression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    path: &Path,
    options: &mut JestRawOptions,
) {
    let mut input = super::shared::expression_value(value, bindings);
    loop {
        match super::unwrap_ts_wrappers(input) {
            Expression::AwaitExpression(a) => input = &a.argument,
            Expression::CallExpression(call) => {
                for expr in call.arguments.iter().filter_map(|a| a.as_expression()) {
                    let Expression::ObjectExpression(obj) =
                        super::shared::expression_value(expr, bindings)
                    else {
                        continue;
                    };
                    for key in [
                        "setupFiles",
                        "setupFilesAfterEnv",
                        "globalSetup",
                        "globalTeardown",
                    ] {
                        if let Some(setting) =
                            super::shared::property_expression_deep(obj, key, bindings)
                        {
                            let mut candidates = JestRawOptions::default();
                            replace(
                                key,
                                super::shared::expression_value(setting, bindings),
                                bindings,
                                source,
                                path,
                                &mut candidates,
                            );
                            options.setup_files.extend(candidates.setup_files);
                            options.global_setup.extend(candidates.global_setup);
                        }
                    }
                }
                if !matches!(call.callee, Expression::CallExpression(_)) {
                    return;
                }
                input = &call.callee;
            }
            _ => return,
        }
    }
}

pub(super) fn module_writes<'a>(
    program: &'a oxc_ast::ast::Program<'a>,
    object: &'a oxc_ast::ast::ObjectExpression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    source: &str,
    path: &Path,
    options: &mut JestRawOptions,
) {
    use crate::integration_tests::{runner_config::record_jest_gap, types::JestGap};
    use oxc_span::GetSpan;
    for key in [
        "setupFiles",
        "setupFilesAfterEnv",
        "globalSetup",
        "globalTeardown",
    ] {
        if let Some(value) = super::shared::property_expression_deep(object, key, bindings) {
            if super::shared::callback::module_changes(program, value, bindings) {
                let line = super::line_number(source, value.span().start) as u32;
                add(options, unread(Some(key), source, value, path, line));
                record_jest_gap(path, JestGap::Setting(key.to_owned()));
            }
        }
    }
}
