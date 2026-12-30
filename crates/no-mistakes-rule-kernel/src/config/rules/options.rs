use anyhow::Result;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_yaml::Value;

/// Authored options, including common policy keys. Use [super::RuleDef::try_rule_options]
/// to decode rule-specific settings after policy validation.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, ref_cast::RefCastCustom)]
#[serde(transparent)]
#[repr(transparent)]
pub struct RuleOptions(pub(crate) Value);

impl RuleOptions {
    /// Construct the empty mapping used when a rule omits its options.
    pub fn empty_mapping() -> Self {
        Self(Value::Mapping(Default::default()))
    }

    /// Preserve the serialized shape of a caller's settings.
    pub fn new(options: impl Serialize) -> Result<Self> {
        Ok(Self(serde_yaml::to_value(options)?))
    }

    pub fn decode<T: DeserializeOwned>(&self) -> Result<T> {
        Ok(T::deserialize(&self.0)?)
    }

    pub fn deserializer(&self) -> impl serde::Deserializer<'_> {
        &self.0
    }

    /// Null or an empty mapping selects the rule defaults.
    pub fn is_empty(&self) -> bool {
        self.is_null() || self.0.as_mapping().is_some_and(|map| map.is_empty())
    }

    pub fn is_null(&self) -> bool {
        self.0.is_null()
    }

    pub fn is_mapping(&self) -> bool {
        self.0.is_mapping()
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.0.get(key).is_some()
    }

    pub fn string(&self, key: &str) -> Option<&str> {
        self.0.get(key)?.as_str()
    }

    pub fn set(&mut self, key: &str, value: impl Serialize) -> Result<()> {
        let value = serde_yaml::to_value(value)?;
        if self.is_null() {
            *self = Self::empty_mapping();
        }
        anyhow::ensure!(self.is_mapping(), "options must be a mapping");
        self.0[key] = value;
        Ok(())
    }
}

// Borrow nested values without exposing the parser or copying an option tree.
impl RuleOptions {
    #[ref_cast::ref_cast_custom]
    fn borrow_value(value: &Value) -> &Self;
    #[ref_cast::ref_cast_custom]
    fn borrow_value_mut(value: &mut Value) -> &mut Self;

    pub fn get(&self, key: &str) -> Option<&Self> {
        self.0.get(key).map(Self::borrow_value)
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut Self> {
        self.0.get_mut(key).map(Self::borrow_value_mut)
    }

    pub fn as_str(&self) -> Option<&str> {
        self.0.as_str()
    }
    pub fn as_bool(&self) -> Option<bool> {
        self.0.as_bool()
    }
    pub fn as_u64(&self) -> Option<u64> {
        self.0.as_u64()
    }
    pub fn as_sequence(&self) -> Option<impl ExactSizeIterator<Item = &Self>> {
        Some(self.0.as_sequence()?.iter().map(Self::borrow_value))
    }

    pub fn remove(&mut self, key: &str) -> Option<Self> {
        self.0.as_mapping_mut()?.remove(key).map(Self)
    }
}

impl std::ops::Index<&str> for RuleOptions {
    type Output = Self;
    fn index(&self, key: &str) -> &Self {
        Self::borrow_value(&self.0[key])
    }
}

impl std::ops::IndexMut<&str> for RuleOptions {
    fn index_mut(&mut self, key: &str) -> &mut Self {
        Self::borrow_value_mut(&mut self.0[key])
    }
}

impl std::ops::Index<usize> for RuleOptions {
    type Output = Self;
    fn index(&self, index: usize) -> &Self {
        Self::borrow_value(&self.0[index])
    }
}

impl std::ops::IndexMut<usize> for RuleOptions {
    fn index_mut(&mut self, index: usize) -> &mut Self {
        Self::borrow_value_mut(&mut self.0[index])
    }
}

impl From<&str> for RuleOptions {
    fn from(value: &str) -> Self {
        Self(value.into())
    }
}

impl From<String> for RuleOptions {
    fn from(value: String) -> Self {
        Self(value.into())
    }
}

impl PartialEq<&str> for RuleOptions {
    fn eq(&self, value: &&str) -> bool {
        self.0 == *value
    }
}
impl PartialEq<bool> for RuleOptions {
    fn eq(&self, value: &bool) -> bool {
        self.0 == *value
    }
}

impl RuleOptions {
    pub fn keys(&self) -> Option<impl Iterator<Item = &Self>> {
        Some(self.0.as_mapping()?.keys().map(Self::borrow_value))
    }

    pub fn retain_keys(&mut self, mut keep: impl FnMut(&Self) -> bool) {
        if let Some(map) = self.0.as_mapping_mut() {
            map.retain(|key, _| keep(Self::borrow_value(key)));
        }
    }
}

impl FromIterator<RuleOptions> for RuleOptions {
    fn from_iter<T: IntoIterator<Item = RuleOptions>>(items: T) -> Self {
        Self(Value::Sequence(
            items.into_iter().map(|item| item.0).collect(),
        ))
    }
}
