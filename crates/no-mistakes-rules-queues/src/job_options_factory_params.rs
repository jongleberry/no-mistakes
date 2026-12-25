//! What the parameters of a queue factory can bring to `defaultJobOptions`.
use super::super::super::extract_model::{
    FactoryArgOptions, JobOptionEvidence, Passthrough, PassthroughKind,
};
use super::super::super::object_bindings::ObjectBindings;
use super::super::defaults::{option_keys_evidence, queue_defaults_with_flag};
use no_mistakes_ts_facts::ast::property_key_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    BindingPattern, ChainElement, Expression, FormalParameter, FormalParameters, LogicalOperator,
    ObjectPattern,
};

#[derive(Default)]
struct Param {
    /// The name that holds the queue options, `defaultJobOptions` included.
    options: Option<String>,
    /// The name that a destructured `defaultJobOptions` gets.
    defaults: Option<String>,
    /// The rest of the options, after `defaultJobOptions` was taken out.
    rest: Option<String>,
    /// `{ defaultJobOptions = ... }`.
    member_default: Option<JobOptionEvidence>,
    /// `options = ...`, for a call that passes nothing.
    when_absent: Option<FactoryArgOptions>,
}

pub(super) struct Params(Vec<Param>);

impl Params {
    pub(super) fn read(params: &FormalParameters<'_>, bindings: &ObjectBindings<'_>) -> Self {
        Self(
            params
                .items
                .iter()
                .map(|param| read_param(param, bindings))
                .collect(),
        )
    }

    /// `options`, as the whole second argument or spread into it.
    pub(super) fn options(&self, expr: &Expression<'_>) -> Option<Passthrough> {
        let Expression::Identifier(id) = or_empty(expr) else {
            return None;
        };
        self.find(PassthroughKind::OptionsAfterDefaults, |param| {
            param.options.as_deref() == Some(id.name.as_str())
        })
    }

    /// `options.defaultJobOptions`, or its destructured name.
    pub(super) fn defaults(
        &self,
        expr: &Expression<'_>,
        kind: PassthroughKind,
    ) -> Option<Passthrough> {
        let member = match or_empty(expr) {
            Expression::Identifier(id) => {
                return self.find(kind, |param| {
                    param.defaults.as_deref() == Some(id.name.as_str())
                });
            }
            Expression::StaticMemberExpression(member) => member,
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::StaticMemberExpression(member) => member,
                _ => return None,
            },
            _ => return None,
        };
        if member.property.name != "defaultJobOptions" {
            return None;
        }
        let mut found = self.options(&member.object)?;
        found.kind = kind;
        Some(found)
    }

    /// Whether the name is a rest object that cannot hold `defaultJobOptions`.
    pub(super) fn is_rest(&self, expr: &Expression<'_>) -> bool {
        matches!(unwrap_ts_wrappers(expr), Expression::Identifier(id)
            if self.0.iter().any(|param| param.rest.as_deref() == Some(id.name.as_str())))
    }

    pub(super) fn has(&self, name: &str) -> bool {
        self.holds_options(name).is_some()
    }

    /// `Some(true)` for a parameter that holds the queue options, `Some(false)` for
    /// one that holds only `defaultJobOptions`.
    pub(super) fn holds_options(&self, name: &str) -> Option<bool> {
        let is = |held: &Option<String>| held.as_deref() == Some(name);
        self.0.iter().find_map(|param| {
            if is(&param.options) || is(&param.rest) {
                Some(true)
            } else {
                is(&param.defaults).then_some(false)
            }
        })
    }

    fn find(&self, kind: PassthroughKind, is: impl Fn(&Param) -> bool) -> Option<Passthrough> {
        let index = self.0.iter().position(is)?;
        let param = &self.0[index];
        Some(Passthrough {
            index,
            kind,
            when_absent: param.when_absent.clone(),
            member_default: param.member_default.clone(),
            after: Default::default(),
        })
    }
}

/// `options` for `options ?? {}`: the empty object sets nothing.
fn or_empty<'e, 'a>(expr: &'e Expression<'a>) -> &'e Expression<'a> {
    let expr = unwrap_ts_wrappers(expr);
    match expr {
        Expression::LogicalExpression(logical)
            if logical.operator != LogicalOperator::And
                && matches!(unwrap_ts_wrappers(&logical.right),
                    Expression::ObjectExpression(object) if object.properties.is_empty()) =>
        {
            unwrap_ts_wrappers(&logical.left)
        }
        _ => expr,
    }
}

fn read_param(param: &FormalParameter<'_>, bindings: &ObjectBindings<'_>) -> Param {
    let mut out = match &param.pattern {
        BindingPattern::BindingIdentifier(id) => Param {
            options: Some(id.name.to_string()),
            ..Param::default()
        },
        BindingPattern::ObjectPattern(pattern) => read_pattern(pattern, bindings),
        _ => Param::default(),
    };
    out.when_absent = param.initializer.as_ref().map(|value| {
        let (sets_defaults, evidence) = queue_defaults_with_flag(value, bindings);
        FactoryArgOptions::Options {
            sets_defaults,
            evidence,
        }
    });
    out
}

fn read_pattern(pattern: &ObjectPattern<'_>, bindings: &ObjectBindings<'_>) -> Param {
    let mut out = Param::default();
    let mut taken = false;
    let mut computed = false;
    for property in &pattern.properties {
        match property_key_name(&property.key).as_deref() {
            Some("defaultJobOptions") => taken = true,
            Some(_) => continue,
            None => {
                computed = true;
                continue;
            }
        }
        match &property.value {
            BindingPattern::BindingIdentifier(id) => out.defaults = Some(id.name.to_string()),
            BindingPattern::AssignmentPattern(assign) => {
                if let BindingPattern::BindingIdentifier(id) = &assign.left {
                    out.defaults = Some(id.name.to_string());
                    out.member_default = Some(option_keys_evidence(&assign.right, bindings));
                }
            }
            _ => {}
        }
    }
    if let Some(BindingPattern::BindingIdentifier(id)) =
        pattern.rest.as_ref().map(|rest| &rest.argument)
    {
        let name = Some(id.name.to_string());
        // A computed key may have taken the defaults out, so the rest is unknown.
        if taken {
            out.rest = name;
        } else if !computed {
            out.options = name;
        }
    }
    out
}
