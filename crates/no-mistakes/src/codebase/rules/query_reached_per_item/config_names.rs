// Match full spellings or just the final member. Transaction names are exact only.

fn functions(config: &EffectKindConfig) -> impl Iterator<Item = &str> {
    config
        .functions
        .iter()
        .chain(config.categories.values().flatten())
        .map(String::as_str)
}

fn matches_name(name: &str, contains: impl Fn(&str) -> bool) -> bool {
    contains(name)
        || name
            .rsplit_once('.')
            .is_some_and(|(_, terminal)| contains(terminal))
}

fn classify(
    config: &EffectKindConfig,
    name: &str,
    contains: impl Fn(&str) -> bool,
) -> Option<bool> {
    if config
        .transaction_functions
        .iter()
        .any(|value| value == name)
    {
        Some(true)
    } else {
        matches_name(name, contains).then_some(false)
    }
}

pub(super) fn sink(config: &EffectKindConfig, name: &str) -> Option<bool> {
    classify(config, name, |key| {
        functions(config).any(|value| value == key)
    })
}

pub(super) fn exempt(config: &EffectKindConfig, name: &str) -> bool {
    matches_name(name, |key| {
        config.batch_functions.iter().any(|value| value == key)
    })
}
