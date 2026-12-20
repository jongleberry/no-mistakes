use super::super::records;
use super::{rewrite_records, FxHashMap, FxHashSet, Value, Values};

fn exposed() -> (FxHashSet<*const ()>, Values) {
    let values = Values::from(vec![Value::Primitive]);
    let mut records = records::fx_set();
    records.insert(values.identity());
    (records, values)
}

fn rewrite(value: &Value, records: &FxHashSet<*const ()>) -> Value {
    rewrite_records(
        value,
        records,
        &mut FxHashMap::default(),
        &mut FxHashMap::default(),
    )
}

fn target(records: &FxHashSet<*const ()>, values: &Values) -> Value {
    assert!(records.contains(&values.identity()));
    Value::Record(values.clone(), vec!["id".to_string()])
}

#[test]
fn rewrite_records_rewrites_every_container_variant() {
    let (records, values) = exposed();
    let exposed = target(&records, &values);
    let Value::Object(_) = rewrite(&exposed, &records) else {
        panic!("exposed record must become an object")
    };

    for (label, value) in [
        ("promise", Value::Promise(Box::new(exposed.clone()))),
        (
            "evaluated",
            Value::Evaluated(Box::new(exposed.clone()), true),
        ),
        (
            "aggregate",
            Value::Aggregate(Values::from(vec![exposed.clone()])),
        ),
        (
            "references",
            Value::References(Values::from(vec![exposed.clone()])),
        ),
        ("object", Value::Object(Values::from(vec![exposed.clone()]))),
        ("joined", Value::Joined(Values::from(vec![exposed.clone()]))),
        (
            "possible",
            Value::Possible(Values::from(vec![exposed.clone()])),
        ),
    ] {
        let rewritten = rewrite(&value, &records);
        match (&value, &rewritten) {
            (Value::Promise(_), Value::Promise(inner)) => {
                assert!(matches!(**inner, Value::Object(_)));
            }
            (Value::Evaluated(_, complete), Value::Evaluated(inner, rewritten_complete)) => {
                assert_eq!(complete, rewritten_complete);
                assert!(matches!(**inner, Value::Object(_)));
            }
            (Value::Aggregate(_), Value::Aggregate(values))
            | (Value::References(_), Value::References(values))
            | (Value::Object(_), Value::Object(values))
            | (Value::Joined(_), Value::Joined(values))
            | (Value::Possible(_), Value::Possible(values)) => {
                assert!(matches!(values[0], Value::Object(_)), "{label}");
            }
            _ => panic!("{label} changed variant"),
        }
    }
}

#[test]
fn rewrite_records_keeps_unexposed_records_scalars_and_reuses_shared_rewrites() {
    let (records, values) = exposed();
    let exposed = target(&records, &values);
    let unexposed_values = Values::from(vec![exposed]);
    let unexposed = Value::Record(unexposed_values, vec!["id".to_string()]);
    let Value::Record(rewritten, keys) = rewrite(&unexposed, &records) else {
        panic!("unexposed record must remain a record")
    };
    assert_eq!(keys, vec!["id".to_string()]);
    assert!(matches!(rewritten[0], Value::Object(_)));
    assert!(matches!(
        rewrite(&Value::Number(1), &records),
        Value::Number(1)
    ));

    let shared = Values::from(vec![target(&records, &values)]);
    let repeated = Value::Object(Values::from(vec![
        Value::Object(shared.clone()),
        Value::Object(shared),
    ]));
    let Value::Object(rewritten) = rewrite(&repeated, &records) else {
        panic!("object must remain an object")
    };
    assert!(matches!(rewritten[0], Value::Object(_)));
    assert!(matches!(rewritten[1], Value::Object(_)));
}
