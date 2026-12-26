use super::super::super::extract_model::{JobOptionEvidence, Passthrough, PassthroughKind};
use super::super::super::extract_visitor::QueueVisitor;
use super::super::defaults::{option_keys_evidence, queue_defaults_with_flag};
use super::super::retention_read::from_properties;
use super::params::Params;
use crate::object_bindings::ObjectBindings;
use no_mistakes_ts_facts::ast::property_key_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, LogicalOperator, ObjectExpression, ObjectPropertyKind};

pub(super) fn inspect_options_object(
    visitor: &QueueVisitor<'_>,
    object: &ObjectExpression<'_>,
    params: &Params,
) -> (JobOptionEvidence, Option<Passthrough>) {
    let mut read = OptionsObject {
        visitor,
        params,
        evidence: JobOptionEvidence::default(),
        passthrough: None,
    };
    for property in &object.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(prop) => {
                read.member(property_key_name(&prop.key).as_deref(), Some(&prop.value));
            }
            ObjectPropertyKind::MethodProperty(prop) => {
                read.member(property_key_name(&prop.key).as_deref(), None);
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                read.spread(unwrap_ts_wrappers(&spread.argument));
            }
        }
    }
    (read.evidence, read.passthrough)
}

/// The defaults after each property in source order. A later one replaces them.
struct OptionsObject<'a, 'b> {
    visitor: &'b QueueVisitor<'a>,
    params: &'b Params,
    evidence: JobOptionEvidence,
    passthrough: Option<Passthrough>,
}

impl OptionsObject<'_, '_> {
    /// A member without a value is a method. Without a key, it is computed.
    fn member(&mut self, key: Option<&str>, value: Option<&Expression<'_>>) {
        if key.is_some_and(|key| key != "defaultJobOptions") {
            return;
        }
        (self.evidence, self.passthrough) = match value.filter(|_| key.is_some()) {
            Some(value) => read_default_member(self.visitor, value, self.params),
            None => (JobOptionEvidence::open(), None),
        };
    }

    fn spread(&mut self, value: &Expression<'_>) {
        let bindings = &self.visitor.object_bindings;
        if self.params.is_rest(value) {
            return;
        }
        if let Some(found) = self.params.options(value) {
            self.spread_parameter(found);
        } else if !cannot_set_defaults(value, bindings) {
            let (sets, evidence) = queue_defaults_with_flag(value, bindings);
            if sets {
                (self.evidence, self.passthrough) = (evidence, None);
            }
        }
    }

    /// Only one parameter is followed to the call.
    fn spread_parameter(&mut self, found: Passthrough) {
        if let Some(earlier) = self.passthrough.take() {
            if earlier.index != found.index {
                self.evidence = JobOptionEvidence::open();
                return;
            }
            // A call that passes no defaults leaves those that the body merged.
            self.evidence.retention.absorb(&earlier.after, false);
        }
        self.passthrough = Some(found);
    }
}

fn read_default_member(
    visitor: &QueueVisitor<'_>,
    expr: &Expression<'_>,
    params: &Params,
) -> (JobOptionEvidence, Option<Passthrough>) {
    let bindings = &visitor.object_bindings;
    let replaces = |expr| params.defaults(expr, PassthroughKind::OptionsAfterDefaults);
    let expr = unwrap_ts_wrappers(expr);
    if let Some(passed) = replaces(expr) {
        return (JobOptionEvidence::default(), Some(passed));
    }
    let object = match expr {
        Expression::LogicalExpression(logical) if logical.operator != LogicalOperator::And => {
            return match replaces(&logical.left) {
                Some(passed) => (option_keys_evidence(&logical.right, bindings), Some(passed)),
                None => (JobOptionEvidence::open(), None),
            };
        }
        Expression::ObjectExpression(object) => object,
        _ => return (option_keys_evidence(expr, bindings), None),
    };
    let merges = |property: &ObjectPropertyKind<'_>| match property {
        ObjectPropertyKind::SpreadProperty(spread) => {
            params.defaults(&spread.argument, PassthroughKind::MergeIntoDefaults)
        }
        _ => None,
    };
    let mut entries = object.properties.iter().enumerate();
    let Some((at, mut passed)) = entries.find_map(|(at, property)| Some((at, merges(property)?)))
    else {
        return (option_keys_evidence(expr, bindings), None);
    };
    let mut out = JobOptionEvidence::default();
    for (index, property) in object.properties.iter().enumerate() {
        let key = match property {
            ObjectPropertyKind::ObjectProperty(prop) => property_key_name(&prop.key),
            ObjectPropertyKind::MethodProperty(prop) => property_key_name(&prop.key),
            ObjectPropertyKind::SpreadProperty(spread) => {
                if index != at {
                    out.absorb(&option_keys_evidence(&spread.argument, bindings));
                }
                continue;
            }
        };
        match key {
            Some(name) => {
                out.keys.insert(name.into_owned());
            }
            None => out.open = true,
        }
    }
    // The last value wins, so the merge needs what stands before and after it.
    out.retention = from_properties(&object.properties[..at], bindings);
    for property in &object.properties[at + 1..] {
        let mut set = from_properties(std::slice::from_ref(property), bindings);
        if !names_its_key(property) {
            // An object that is not read may set nothing, so the caller's value stays.
            set.forget_unknown();
        }
        passed.after.absorb(&set, false);
    }
    (out, Some(passed))
}

fn names_its_key(property: &ObjectPropertyKind<'_>) -> bool {
    match property {
        ObjectPropertyKind::ObjectProperty(prop) => property_key_name(&prop.key).is_some(),
        ObjectPropertyKind::MethodProperty(prop) => property_key_name(&prop.key).is_some(),
        ObjectPropertyKind::SpreadProperty(_) => false,
    }
}

/// `isTest && { prefix: "t" }`: no value that is spread holds `defaultJobOptions`.
fn cannot_set_defaults(expr: &Expression<'_>, bindings: &ObjectBindings<'_>) -> bool {
    let all = |values: [&Expression<'_>; 2]| {
        values
            .iter()
            .all(|value| cannot_set_defaults(value, bindings))
    };
    match unwrap_ts_wrappers(expr) {
        // The left side is spread only when it is falsy, which adds nothing.
        Expression::LogicalExpression(logical) if logical.operator == LogicalOperator::And => {
            cannot_set_defaults(&logical.right, bindings)
        }
        Expression::LogicalExpression(logical) => all([&logical.left, &logical.right]),
        Expression::ConditionalExpression(choice) => all([&choice.consequent, &choice.alternate]),
        Expression::BooleanLiteral(_) | Expression::NullLiteral(_) => true,
        Expression::Identifier(id) if id.name == "undefined" => true,
        value => !queue_defaults_with_flag(value, bindings).0,
    }
}
