//! Call-site builder shapes for [`super::Reader`].

use crate::embedded::helpers::program::Program;

/// Call-site builder status of one argument passed to a helper.
#[derive(Clone, PartialEq, Eq)]
pub enum CallArg {
    /// Holds no `SQLStatement` builder (plain data, NOT a callable receiver).
    NoBuilder,
    /// Directly a `SQLStatement` builder (`Val::Sql(_)`).
    Builder,
    /// Closed (`open == false`) or open (`open == true`) object literal.
    Object(Vec<(String, CallArg)>, bool),
    /// May hold a builder at unknown depth.
    MayHoldBuilder,
}

#[derive(Clone, Copy)]
pub(super) enum ArgMode<'a> {
    Strict,
    CallSite(&'a [CallArg]),
    Potential,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ArgRole {
    NoBuilder,
    Builder,
    MayHoldBuilder,
}

pub(super) fn binds_param(helper: &Program, name: &str) -> bool {
    helper.params.iter().any(|param| match &param.fields {
        Some(fields) => fields.iter().any(|field| field.name == name),
        None => param.name == name,
    })
}

pub(super) fn param_arg(helper: &Program, args: &[CallArg], name: &str) -> ArgRole {
    for (index, param) in helper.params.iter().enumerate() {
        let arg = args.get(index);
        match &param.fields {
            None if param.name == name => return direct_role(arg),
            Some(fields) => {
                if let Some(field) = fields.iter().find(|field| field.name == name) {
                    return field_role(arg, &field.key);
                }
            }
            None => {}
        }
    }
    ArgRole::MayHoldBuilder
}

fn direct_role(arg: Option<&CallArg>) -> ArgRole {
    match arg {
        None | Some(CallArg::NoBuilder) => ArgRole::NoBuilder,
        Some(CallArg::Builder) => ArgRole::Builder,
        Some(CallArg::Object(..) | CallArg::MayHoldBuilder) => ArgRole::MayHoldBuilder,
    }
}

fn field_role(arg: Option<&CallArg>, key: &str) -> ArgRole {
    match arg {
        None | Some(CallArg::NoBuilder) => ArgRole::NoBuilder,
        Some(CallArg::Object(props, open)) => match props.iter().find(|(k, _)| k == key) {
            Some((_, value)) => direct_role(Some(value)),
            None if !*open => ArgRole::NoBuilder,
            None => ArgRole::MayHoldBuilder,
        },
        _ => ArgRole::MayHoldBuilder,
    }
}
