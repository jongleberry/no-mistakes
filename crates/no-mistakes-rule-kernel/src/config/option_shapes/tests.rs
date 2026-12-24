use super::{exactly_one, plain_expectation};

#[derive(Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Limit {
    seconds: u64,
}

#[derive(Debug, PartialEq)]
enum Setting {
    Off(()),
    Enabled(bool),
    Seconds(u64),
    Name(String),
    Names(Vec<String>),
    Limit(Limit),
}

crate::option_shapes!(
    Setting,
    "null, a boolean, a number, a string, a list, or a mapping",
    null => Off,
    boolean => Enabled,
    number => Seconds,
    string => Name,
    list => Names,
    mapping => Limit,
);

#[derive(Debug, PartialEq)]
enum Names {
    One(String),
    Many(Vec<String>),
}

crate::option_shapes!(Names, "a name or a list of names", string => One, list => Many);

fn setting(yaml: &str) -> Result<Setting, String> {
    serde_yaml::from_str(yaml).map_err(|error| error.to_string())
}

#[test]
fn each_yaml_shape_selects_its_variant() {
    assert_eq!(setting("null"), Ok(Setting::Off(())));
    assert_eq!(setting("true"), Ok(Setting::Enabled(true)));
    assert_eq!(setting("5"), Ok(Setting::Seconds(5)));
    assert_eq!(setting("web"), Ok(Setting::Name("web".into())));
    assert_eq!(setting("[web]"), Ok(Setting::Names(vec!["web".into()])));
    assert_eq!(
        setting("seconds: 5"),
        Ok(Setting::Limit(Limit { seconds: 5 }))
    );
}

#[test]
fn a_wrong_field_keeps_its_own_error() {
    let unknown = setting("second: 5").unwrap_err();
    assert!(
        unknown.contains("unknown field `second`, expected `seconds`"),
        "{unknown}"
    );
    for number in ["-1", "1.5"] {
        let error = setting(number).unwrap_err();
        assert!(error.contains("expected u64"), "{error}");
    }
}

#[test]
fn a_shape_that_does_not_fit_names_the_accepted_ones() {
    for yaml in ["null", "true", "5", "name: web"] {
        let error = serde_yaml::from_str::<Names>(yaml).unwrap_err().to_string();
        assert!(
            error.contains("expected a name or a list of names"),
            "{error}"
        );
    }
}

#[test]
fn one_selector_must_be_set() {
    let accepts = "set `file` or `glob`";
    assert_eq!(exactly_one([None, Some(1)], accepts), Ok(1));
    assert_eq!(
        exactly_one::<u8>([None, None], accepts),
        Err("one key is missing; set `file` or `glob`".into())
    );
    assert_eq!(
        exactly_one([Some(1), Some(2)], accepts),
        Err("2 selectors are set; set `file` or `glob`".into())
    );
}

#[test]
fn rust_types_become_yaml_shapes() {
    for (error, plain) in [
        (
            "invalid type: unit value, expected usize",
            "invalid type: null, expected a whole number, 0 or more",
        ),
        (
            "invalid type: string \"a\", expected i64",
            "invalid type: string \"a\", expected a whole number",
        ),
        (
            "invalid type: map, expected f64",
            "invalid type: map, expected a number",
        ),
        (
            "invalid type: map, expected a Value::Tagged enum",
            "invalid type: map, expected a string",
        ),
        (
            "invalid type: string \"a\", expected struct Limit",
            "invalid type: string \"a\", expected a mapping",
        ),
        (
            "invalid type: map, expected a sequence",
            "invalid type: map, expected a sequence",
        ),
        ("missing field `seconds`", "missing field `seconds`"),
    ] {
        assert_eq!(plain_expectation(error), plain);
    }
}
