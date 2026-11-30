use std::collections::BTreeSet;

pub struct LockHelperNames {
    names: BTreeSet<String>,
    folded_sql_names: BTreeSet<String>,
}

impl LockHelperNames {
    pub fn new(names: BTreeSet<String>) -> Self {
        let folded_sql_names = names.iter().map(|name| name.to_ascii_lowercase()).collect();
        Self {
            names,
            folded_sql_names,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    pub fn matches(&self, name: &str, terminal: &str) -> bool {
        self.names.contains(name) || self.names.contains(terminal)
    }

    pub fn matches_sql(&self, name: &str, terminal: &str) -> bool {
        self.matches(name, terminal)
            || self.folded_sql_names.contains(name)
            || self.folded_sql_names.contains(terminal)
    }
}
