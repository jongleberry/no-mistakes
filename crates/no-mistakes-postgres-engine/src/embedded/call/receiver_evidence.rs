use std::collections::BTreeSet;

/// Factory and type names observed on an unproven receiver.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EmbeddedSqlReceiverEvidence {
    pub factory_names: BTreeSet<String>,
    pub type_names: BTreeSet<String>,
    #[doc(hidden)]
    pub has_opaque_provenance: bool,
    #[doc(hidden)]
    pub ambiguous_export: bool,
    #[doc(hidden)]
    pub has_factory_or_constructor_provenance: bool,
}

impl EmbeddedSqlReceiverEvidence {
    pub fn factory(name: &str) -> Self {
        let mut evidence = Self::default();
        evidence.insert_factory(name);
        evidence
    }

    pub fn constructor_type(name: &str) -> Self {
        let mut evidence = Self::annotated_type(name);
        evidence.has_factory_or_constructor_provenance = true;
        evidence
    }

    pub fn annotated_type(name: &str) -> Self {
        let mut evidence = Self::default();
        evidence.insert_type(name);
        evidence
    }

    pub fn insert_factory(&mut self, name: &str) {
        self.has_factory_or_constructor_provenance = true;
        if !name.is_empty() {
            self.factory_names.insert(name.to_owned());
        }
    }

    pub fn insert_type(&mut self, name: &str) {
        if !name.is_empty() {
            self.type_names.insert(name.to_owned());
        }
    }

    pub fn mark_opaque(&mut self) {
        self.has_opaque_provenance = true;
    }

    pub fn merge(&mut self, other: Self) {
        self.factory_names.extend(other.factory_names);
        self.type_names.extend(other.type_names);
        self.ambiguous_export |= other.ambiguous_export;
        self.has_opaque_provenance |= other.has_opaque_provenance;
        self.has_factory_or_constructor_provenance |= other.has_factory_or_constructor_provenance;
    }

    pub fn matches(&self, factory_names: &[String], type_names: &[String]) -> bool {
        self.factory_names
            .iter()
            .any(|name| factory_names.iter().any(|factory| factory == name))
            || self
                .type_names
                .iter()
                .any(|name| type_names.iter().any(|ty| ty == name))
    }

    pub fn retains_candidate(&self, factory_names: &[String], type_names: &[String]) -> bool {
        self.has_opaque_provenance
            || !self.has_factory_or_constructor_provenance
            || self.matches(factory_names, type_names)
    }
}
