use super::{shared, unwrap_ts_wrappers, Expression, ObjectPropertyKind};

// Only prove absence. An opaque branch or a computed key can still override
// inherited selection options, so do not evaluate either branch or guess which one will run.
pub(super) fn preserves_selection(expression: &Expression<'_>) -> bool {
    let mut pending = vec![expression];
    while let Some(value) = pending.pop() {
        match unwrap_ts_wrappers(value) {
            Expression::ConditionalExpression(choice) => {
                pending.extend([&choice.consequent, &choice.alternate]);
            }
            Expression::ObjectExpression(object) => {
                for property in &object.properties {
                    let key = match property {
                        ObjectPropertyKind::ObjectProperty(p) => &p.key,
                        ObjectPropertyKind::MethodProperty(p) => &p.key,
                        ObjectPropertyKind::SpreadProperty(p) => {
                            pending.push(&p.argument);
                            continue;
                        }
                    };
                    if matches!(
                        shared::property_key_name(key).as_deref(),
                        None | Some(
                            "projects"
                                | "testDir"
                                | "testMatch"
                                | "testIgnore"
                                | "name"
                                | "use"
                                | "baseURL"
                                | "testIdAttribute"
                        )
                    ) {
                        return false;
                    }
                }
            }
            _ => return false,
        }
    }
    true
}
