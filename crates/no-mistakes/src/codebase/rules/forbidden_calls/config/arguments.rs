use anyhow::{bail, Result};
use no_mistakes_rule_kernel::config::option_shapes::exactly_one;
use serde::Deserialize;

#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(in super::super) enum UnknownArguments {
    #[default]
    Finding,
    Ignore,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in super::super) struct ArgumentConditions {
    pub(in super::super) all: Vec<ArgumentPredicate>,
}

#[derive(Debug, Clone, PartialEq)]
pub(in super::super) enum Literal {
    String(String),
    Boolean(bool),
    Number(f64),
    Null(()),
}

no_mistakes_rule_kernel::option_shapes!(Literal, "a string, a number, true, false or null", string => String, boolean => Boolean, number => Number, null => Null);

/// One condition on the literal argument at `position`, or on its `property`.
#[derive(Debug, Deserialize)]
#[serde(try_from = "PredicateFields")]
pub(in super::super) struct ArgumentPredicate {
    pub(in super::super) position: usize,
    pub(in super::super) property: Option<String>,
    pub(in super::super) condition: Condition,
}

#[derive(Debug)]
pub(in super::super) enum Condition {
    Equals(Literal),
    Includes(Literal),
    Excludes(Literal),
}

const CONDITION_SHAPES: &str =
    "an argument condition sets one of `equals`, `arrayIncludes` or `arrayExcludes`";

#[derive(Deserialize)]
#[serde(
    rename_all = "camelCase",
    deny_unknown_fields,
    expecting = "a mapping with `position` and one of `equals`, `arrayIncludes` or `arrayExcludes`"
)]
struct PredicateFields {
    position: usize,
    property: Option<String>,
    #[serde(default, deserialize_with = "present")]
    equals: Option<Literal>,
    #[serde(default, deserialize_with = "present")]
    array_includes: Option<Literal>,
    #[serde(default, deserialize_with = "present")]
    array_excludes: Option<Literal>,
}

// `equals: null` compares with null. An `Option` would read it as an absent field.
fn present<'de, D>(value: D) -> std::result::Result<Option<Literal>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Literal::deserialize(value).map(Some)
}

impl TryFrom<PredicateFields> for ArgumentPredicate {
    type Error = String;

    fn try_from(fields: PredicateFields) -> std::result::Result<Self, String> {
        let conditions = [
            fields.equals.map(Condition::Equals),
            fields.array_includes.map(Condition::Includes),
            fields.array_excludes.map(Condition::Excludes),
        ];
        Ok(Self {
            position: fields.position,
            property: fields.property,
            condition: exactly_one(conditions, CONDITION_SHAPES)?,
        })
    }
}

pub(in super::super) fn validate(conditions: &ArgumentConditions) -> Result<()> {
    if conditions.all.is_empty() || conditions.all.len() > 16 {
        bail!("forbidden-calls: whenArguments.all requires between 1 and 16 predicates");
    }
    for predicate in &conditions.all {
        let (Condition::Equals(literal)
        | Condition::Includes(literal)
        | Condition::Excludes(literal)) = &predicate.condition;
        if matches!(literal, Literal::Number(number) if !number.is_finite())
            || matches!(literal, Literal::String(value) if value.len() > 4096)
        {
            bail!("forbidden-calls: argument literals require finite numbers and strings of at most 4096 bytes");
        }
        if predicate.position >= 32 {
            bail!("forbidden-calls: argument position must be between 0 and 31");
        }
        if predicate
            .property
            .as_ref()
            .is_some_and(|name| name.is_empty() || name.len() > 128)
        {
            bail!("forbidden-calls: argument property requires a nonempty literal name of at most 128 bytes");
        }
    }
    Ok(())
}
