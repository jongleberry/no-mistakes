use super::{BoundArguments, FlowValue, ValueExpression};

#[derive(Default)]
struct Provenance {
    possible: bool,
    typed: Vec<(String, String)>,
    members: Vec<(String, String, String)>,
    factories: Vec<(String, String)>,
}

pub(super) fn agreed_value(values: Vec<FlowValue>) -> FlowValue {
    let mut values = values.into_iter().map(|value| {
        let mut provenance = Provenance::default();
        let value = normalize(value, &mut provenance);
        (value, provenance)
    });
    // Parameters supply a default candidate; indexed return lists are non-empty.
    let (mut first, mut shared) = values.next().expect("agreement requires a candidate value");
    for (mut value, provenance) in values {
        intersect_literals(&mut first, &mut value);
        if value != first {
            return FlowValue::Unknown;
        }
        shared.possible |= provenance.possible;
        shared
            .typed
            .retain(|origin| provenance.typed.contains(origin));
        shared
            .members
            .retain(|origin| provenance.members.contains(origin));
        shared
            .factories
            .retain(|origin| provenance.factories.contains(origin));
    }
    let first = if shared.possible {
        FlowValue::Possible(Box::new(first))
    } else {
        first
    };
    if shared.typed.is_empty() && shared.members.is_empty() && shared.factories.is_empty() {
        return first;
    }
    FlowValue::Provenance {
        executor: Box::new(first),
        typed: shared.typed,
        members: shared.members,
        receiver_factories: shared.factories,
    }
}

// New annotation/member proofs do not participate in ordinary value agreement.
// Only origins common to every input can select a configured effect afterward.
fn normalize(value: FlowValue, provenance: &mut Provenance) -> FlowValue {
    match value {
        FlowValue::Possible(inner) => {
            provenance.possible = true;
            normalize(*inner, provenance)
        }
        FlowValue::Provenance {
            executor,
            typed,
            members,
            receiver_factories,
        } => {
            provenance.typed.extend(typed);
            provenance.members.extend(members);
            provenance.factories.extend(receiver_factories);
            normalize(*executor, provenance)
        }
        FlowValue::Bound { target, arguments } => FlowValue::Bound {
            target: Box::new(normalize(*target, provenance)),
            arguments,
        },
        FlowValue::Promise(inner) => FlowValue::Promise(Box::new(normalize(*inner, provenance))),
        FlowValue::Returned {
            factory,
            executor,
            receiver,
        } => FlowValue::Returned {
            factory,
            executor: Box::new(normalize(*executor, provenance)),
            receiver,
        },
        other => other,
    }
}

// A literal proof can differ without changing the layout of later arguments.
// Keep only common proofs before comparing the normalized callable shapes.
fn intersect_literals(left: &mut FlowValue, right: &mut FlowValue) {
    match (left, right) {
        // Scalar truthiness used to be opaque in ordinary aggregate flow.
        // Forget a disputed field without losing agreement on its siblings.
        (FlowValue::Object { fields: a, .. }, FlowValue::Object { fields: b, .. })
        | (FlowValue::Array { fields: a, .. }, FlowValue::Array { fields: b, .. }) => {
            if std::sync::Arc::ptr_eq(a, b) {
                return;
            }
            let opaque = |field: &ValueExpression| {
                matches!(field, ValueExpression::Scalar(_) | ValueExpression::Unknown)
            };
            let disputed: Vec<_> = a
                .iter()
                .filter_map(|(key, left)| {
                    let right = b.get(key)?;
                    (left != right && opaque(left) && opaque(right)).then(|| key.clone())
                })
                .collect();
            for key in disputed {
                std::sync::Arc::make_mut(a).insert(key.clone(), ValueExpression::Unknown);
                std::sync::Arc::make_mut(b).insert(key, ValueExpression::Unknown);
            }
        }
        (
            FlowValue::Bound {
                target: a,
                arguments: left,
            },
            FlowValue::Bound {
                target: b,
                arguments: right,
            },
        ) => {
            intersect_literals(a, b);
            for (a, b) in left.iter_mut().zip(right) {
                if let (
                    BoundArguments::Known {
                        defined_literals: a,
                        ..
                    },
                    BoundArguments::Known {
                        defined_literals: b,
                        ..
                    },
                ) = (a, b)
                {
                    a.retain(|slot| b.binary_search(slot).is_ok());
                    b.clone_from(a);
                }
            }
        }
        (FlowValue::Promise(a), FlowValue::Promise(b))
        | (FlowValue::Returned { executor: a, .. }, FlowValue::Returned { executor: b, .. }) => {
            intersect_literals(a, b);
        }
        _ => {}
    }
}
