// Bindings point into a file-local arena. Copying a scope or appending a
// variable to itself must not duplicate the entire expression tree.
const STORED: &str = "<url value>";

pub(super) fn is_value(name: &str) -> bool {
    name.starts_with(TEXT) || name.starts_with(STORED)
}

impl Value {
    pub(super) fn binding(name: Option<&str>) -> Self {
        let Some(name) = name else {
            return Self::Text("\0".into());
        };
        if let Some(text) = name.strip_prefix(TEXT) {
            Self::Text(text.into())
        } else if let Some(index) = name.strip_prefix(STORED) {
            index
                .parse()
                .map(Self::Stored)
                .unwrap_or_else(|_| Self::Text("\0".into()))
        } else {
            Self::Imported(name.into())
        }
    }

    pub(super) fn render(
        &self,
        values: &[Self],
        lookup: &impl Fn(&str) -> Option<String>,
    ) -> Vec<(String, bool)> {
        self.expand(values, lookup, &mut 256)
            .unwrap_or_else(|| vec![("\0".into(), false)])
    }

    // Bound repeated aliases and Cartesian products. Exhaustion is an
    // unresolved call, never a truncated list of supposedly complete paths.
    fn expand(
        &self,
        values: &[Self],
        lookup: &impl Fn(&str) -> Option<String>,
        budget: &mut usize,
    ) -> Option<Vec<(String, bool)>> {
        *budget = budget.checked_sub(1)?;
        match self {
            Self::Text(text) => Some(vec![(text.clone(), false)]),
            Self::Imported(name) => {
                Some(vec![(lookup(name).unwrap_or_else(|| "\0".into()), false)])
            }
            Self::Stored(i) => values[*i].expand(values, lookup, budget),
            Self::Choices(arms) => {
                let mut paths = Vec::new();
                for arm in arms {
                    paths.extend(Self::binding(arm.as_deref()).expand(values, lookup, budget)?);
                }
                Some(paths)
            }
            Self::Either(a, b) => {
                let mut paths = a.expand(values, lookup, budget)?;
                paths.extend(b.expand(values, lookup, budget)?);
                Some(paths)
            }
            Self::Join(a, b) => {
                let left = a.expand(values, lookup, budget)?;
                let right = b.expand(values, lookup, budget)?;
                *budget = budget.checked_sub(left.len() * right.len())?;
                let mut paths = Vec::new();
                for (prefix, _) in left {
                    for (suffix, _) in &right {
                        paths.push((format!("{prefix}{suffix}"), true));
                    }
                }
                Some(paths)
            }
            Self::Format(value, percent) => Some(
                value
                    .expand(values, lookup, budget)?
                    .into_iter()
                    .map(|(text, _)| (fields(&text, *percent), true))
                    .collect(),
            ),
        }
    }
}

impl super::Clients {
    pub(super) fn store(&mut self, value: Value) -> String {
        let index = self.values.len();
        self.values.push(value);
        format!("{STORED}{index}")
    }

    pub(in super::super) fn alternatives(
        &mut self,
        left: &super::BTreeMap<String, String>,
        right: &super::BTreeMap<String, String>,
    ) -> super::BTreeMap<String, String> {
        let mut result = super::BTreeMap::new();
        for (key, value) in left.iter().chain(right) {
            if !is_value(value)
                || result.contains_key(key)
                || left.get(key) == right.get(key)
                || [left, right]
                    .iter()
                    .any(|map| map.get(key).is_some_and(|s| super::may_be_client(s)))
            {
                continue;
            }
            let mut arms = super::BTreeSet::new();
            let bindings = [left.get(key), right.get(key)];
            for binding in bindings {
                if let Some(group) = binding.and_then(|s| self.choices(s)) {
                    arms.extend(group.iter().cloned());
                } else {
                    arms.insert(binding.cloned());
                }
            }
            let joined = bindings
                .into_iter()
                .flatten()
                .find(|s| self.choices(s) == Some(&arms))
                .cloned()
                .unwrap_or_else(|| self.store(Value::Choices(arms)));
            result.insert(key.clone(), joined);
        }
        result
    }

    fn choices(&self, binding: &str) -> Option<&super::BTreeSet<Option<String>>> {
        let index = binding.strip_prefix(STORED)?.parse::<usize>().ok()?;
        match self.values.get(index)? {
            Value::Choices(arms) => Some(arms),
            _ => None,
        }
    }
}
