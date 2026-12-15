use super::super::options::{DelaySpec, Target};
use super::{judge_arguments, CallDelayArgs, DelayVerdict};
use no_mistakes_ts_facts::fx::FxHashMap;
use no_mistakes_ts_facts::module_facts::arguments::{
    ArgumentValue, ArgumentValues, InstancePropertyEvidence, InstancePropertyValue,
};
use serde_json::json;

fn arg_target(delay_argument: usize, delay_property: Option<&str>) -> Target {
    Target {
        module: "glide-mq".to_string(),
        export: "GroupRateLimitError".to_string(),
        delay: DelaySpec::Argument {
            index: delay_argument,
            property: delay_property.map(str::to_string),
        },
    }
}

fn instance_target(prop: &str) -> Target {
    Target {
        module: "glide-mq".to_string(),
        export: "Worker.RateLimitError".to_string(),
        delay: DelaySpec::InstanceProperty(prop.to_string()),
    }
}

fn call_args<'a>(
    values: Option<&'a ArgumentValues>,
    absent: Option<&'a [(usize, Option<String>)]>,
    instance: Option<&'a InstancePropertyEvidence>,
) -> CallDelayArgs<'a> {
    CallDelayArgs {
        values,
        absent,
        non_numeric: None,
        incomplete: None,
        instance,
        call_derived_construct: false,
        dynamic_scope: false,
    }
}

fn av(values: Vec<ArgumentValue>) -> ArgumentValues {
    ArgumentValues {
        values,
        spread_from: None,
        path: None,
    }
}

fn ev(key: &str, value: InstancePropertyValue) -> InstancePropertyEvidence {
    let mut properties = FxHashMap::default();
    properties.insert(key.to_string(), value);
    InstancePropertyEvidence {
        properties,
        ..InstancePropertyEvidence::default()
    }
}

#[test]
fn judge_arguments_classifies_positional_object_and_instance_property_targets() {
    let pos0 = arg_target(0, None);
    let empty = av(vec![]);
    let spread = ArgumentValues {
        values: vec![ArgumentValue::Unknown],
        spread_from: Some(0),
        path: None,
    };
    let positive = av(vec![ArgumentValue::Scalar(json!(5000))]);
    let zero = av(vec![ArgumentValue::Scalar(json!(0))]);
    let dynamic_ok = av(vec![ArgumentValue::Unknown]);
    let non_obj_arr = av(vec![ArgumentValue::Array(vec![])]);
    assert!(matches!(
        judge_arguments(&call_args(Some(&empty), None, None), &pos0),
        DelayVerdict::Missing(_)
    ));
    assert!(matches!(
        judge_arguments(&call_args(None, None, None), &pos0),
        DelayVerdict::Unanalyzable(_)
    ));
    assert!(matches!(
        judge_arguments(&call_args(Some(&spread), None, None), &pos0),
        DelayVerdict::Unanalyzable(_)
    ));
    assert_eq!(
        judge_arguments(&call_args(Some(&positive), None, None), &pos0),
        DelayVerdict::Valid
    );
    assert!(matches!(
        judge_arguments(&call_args(Some(&zero), None, None), &pos0),
        DelayVerdict::Missing(_)
    ));
    assert_eq!(
        judge_arguments(&call_args(Some(&dynamic_ok), None, None), &pos0),
        DelayVerdict::Valid
    );
    assert!(matches!(
        judge_arguments(
            &call_args(Some(&dynamic_ok), Some(&[(0, None)]), None),
            &pos0
        ),
        DelayVerdict::Missing(_)
    ));
    assert!(matches!(
        judge_arguments(&call_args(Some(&non_obj_arr), None, None), &pos0),
        DelayVerdict::Missing(_)
    ));

    let prop_target = arg_target(0, Some("retryAfterMs"));
    let obj_with = |key: &str, value: ArgumentValue| {
        let mut map = FxHashMap::default();
        map.insert(key.to_string(), value);
        av(vec![ArgumentValue::Object(map)])
    };
    let valid_obj = obj_with("retryAfterMs", ArgumentValue::Scalar(json!(1500)));
    let bad_prop_obj = obj_with("retryAfterMs", ArgumentValue::Scalar(json!("soon")));
    let dyn_prop_obj = obj_with("retryAfterMs", ArgumentValue::Unknown);
    let other_prop_obj = obj_with("other", ArgumentValue::Scalar(json!(1500)));
    assert_eq!(
        judge_arguments(&call_args(Some(&valid_obj), None, None), &prop_target),
        DelayVerdict::Valid
    );
    assert_eq!(
        judge_arguments(&call_args(Some(&dyn_prop_obj), None, None), &prop_target),
        DelayVerdict::Valid
    );
    assert!(matches!(
        judge_arguments(
            &call_args(
                Some(&dyn_prop_obj),
                Some(&[(0, Some("retryAfterMs".to_string()))]),
                None,
            ),
            &prop_target,
        ),
        DelayVerdict::Missing(_)
    ));
    assert!(matches!(
        judge_arguments(&call_args(Some(&empty), None, None), &prop_target),
        DelayVerdict::Missing(_)
    ));
    assert!(matches!(
        judge_arguments(&call_args(Some(&other_prop_obj), None, None), &prop_target),
        DelayVerdict::Missing(_)
    ));
    assert!(matches!(
        judge_arguments(&call_args(Some(&dynamic_ok), None, None), &prop_target),
        DelayVerdict::Unanalyzable(_)
    ));
    assert!(matches!(
        judge_arguments(
            &call_args(Some(&dynamic_ok), Some(&[(0, None)]), None),
            &prop_target
        ),
        DelayVerdict::Missing(_)
    ));
    assert!(matches!(
        judge_arguments(&call_args(Some(&positive), None, None), &prop_target),
        DelayVerdict::Missing(_)
    ));
    assert!(matches!(
        judge_arguments(&call_args(Some(&bad_prop_obj), None, None), &prop_target),
        DelayVerdict::Missing(_)
    ));

    let inst = instance_target("delayMs");
    let good_ev = ev("delayMs", InstancePropertyValue::Positive);
    let inv_ev = ev("delayMs", InstancePropertyValue::Invalid);
    let abs_ev = ev("delayMs", InstancePropertyValue::AbsentOrNonFinite);
    let other_ev = ev("code", InstancePropertyValue::Invalid);
    let opaque_ev = InstancePropertyEvidence {
        opaque_mutation: true,
        ..InstancePropertyEvidence::default()
    };
    let mut thrown_without_delay = ev("delayMs", InstancePropertyValue::Positive);
    thrown_without_delay.throw_count = 1;
    let mut thrown_with_delay = ev("delayMs", InstancePropertyValue::Positive);
    thrown_with_delay.throw_count = 1;
    thrown_with_delay
        .positive_through_throws
        .insert("delayMs".to_string());
    assert!(matches!(
        judge_arguments(&call_args(None, None, None), &inst),
        DelayVerdict::Unanalyzable(_)
    ));
    assert!(matches!(
        judge_arguments(&call_args(Some(&empty), None, None), &inst),
        DelayVerdict::Missing(_)
    ));
    assert_eq!(
        judge_arguments(&call_args(Some(&empty), None, Some(&good_ev)), &inst),
        DelayVerdict::Valid
    );
    assert!(matches!(
        judge_arguments(&call_args(Some(&empty), None, Some(&inv_ev)), &inst),
        DelayVerdict::Missing(_)
    ));
    assert!(matches!(
        judge_arguments(&call_args(Some(&empty), None, Some(&abs_ev)), &inst),
        DelayVerdict::Missing(_)
    ));
    assert!(matches!(
        judge_arguments(&call_args(Some(&empty), None, Some(&other_ev)), &inst),
        DelayVerdict::Missing(_)
    ));
    assert!(matches!(
        judge_arguments(&call_args(Some(&empty), None, Some(&opaque_ev)), &inst),
        DelayVerdict::Unanalyzable(_)
    ));
    assert!(matches!(
        judge_arguments(
            &call_args(Some(&empty), None, Some(&thrown_without_delay)),
            &inst
        ),
        DelayVerdict::Missing(_)
    ));
    assert_eq!(
        judge_arguments(
            &call_args(Some(&empty), None, Some(&thrown_with_delay)),
            &inst
        ),
        DelayVerdict::Valid
    );
    assert!(matches!(
        judge_arguments(
            &CallDelayArgs {
                values: Some(&empty),
                absent: None,
                non_numeric: None,
                incomplete: None,
                instance: None,
                call_derived_construct: false,
                dynamic_scope: true,
            },
            &inst,
        ),
        DelayVerdict::Unanalyzable(_)
    ));
}
