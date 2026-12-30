//! Early pytest plugin imports and configured collection paths.
use std::path::Path;

pub(super) const PYTEST_CONFIGS: [&str; 7] = [
    "pytest.toml",
    ".pytest.toml",
    "pytest.ini",
    ".pytest.ini",
    "pyproject.toml",
    "tox.ini",
    "setup.cfg",
];

#[derive(Default)]
pub(super) struct Options {
    pub(super) django: bool,
    pub(super) plugins: Option<Vec<String>>,
    pub(super) testpaths: Vec<String>,
}

pub(super) fn parse(path: &Path, text: &str) -> Option<Options> {
    let read = |words: &dyn Fn(&str) -> Option<Vec<String>>, marker: bool| {
        let args = words("addopts");
        let django = marker || args.as_deref().is_some_and(has_settings_option);
        Options {
            django,
            plugins: args.and_then(plugins),
            testpaths: words("testpaths").unwrap_or_default(),
        }
    };
    if path.extension()?.to_str()? == "toml" {
        let config: toml::Value = toml::from_str(text).ok()?;
        Some(read(
            &|key| toml_options(&config, key),
            toml_marker(&config),
        ))
    } else {
        let mut ini = configparser::ini::Ini::new();
        ini.set_multiline(true);
        ini.read(text.to_owned()).ok()?;
        let marker = ini.get_map_ref().values().any(|section| {
            section.iter().any(|(key, value)| {
                key.eq_ignore_ascii_case("DJANGO_SETTINGS_MODULE")
                    || value.as_deref().is_some_and(django_marker)
            })
        });
        Some(read(
            &|key| {
                let options = ini
                    .get("pytest", key)
                    .or_else(|| ini.get("tool:pytest", key));
                shlex::split(&options.unwrap_or_default())
            },
            marker,
        ))
    }
}

fn plugins(args: Vec<String>) -> Option<Vec<String>> {
    let mut words = args.into_iter();
    let mut names = Vec::new();
    while let Some(word) = words.next() {
        if word == "--" {
            break;
        }
        let Some(suffix) = word.strip_prefix("-p") else {
            continue;
        };
        let plugin = if suffix.is_empty() {
            words.next()?
        } else {
            suffix.to_owned()
        };
        if !plugin.is_empty() && !plugin.starts_with("no:") {
            names.push(plugin);
        }
    }
    Some(names)
}

fn toml_options(config: &toml::Value, key: &str) -> Option<Vec<String>> {
    let section = config.get("tool").unwrap_or(config).get("pytest");
    let options =
        section.and_then(|section| section.get("ini_options").unwrap_or(section).get(key));
    match options {
        None => Some(Vec::new()),
        Some(toml::Value::String(value)) => shlex::split(value),
        Some(toml::Value::Array(words)) => words
            .iter()
            .map(|word| word.as_str().map(str::to_owned))
            .collect(),
        _ => None,
    }
}

pub(super) fn django_marker(value: &str) -> bool {
    ["DJANGO_SETTINGS_MODULE", "pytest-django", "pytest_django"]
        .iter()
        .any(|marker| value.contains(marker))
}

fn toml_marker(value: &toml::Value) -> bool {
    match value {
        toml::Value::Table(table) => table
            .iter()
            .any(|(key, val)| django_marker(key) || toml_marker(val)),
        toml::Value::Array(items) => items.iter().any(toml_marker),
        toml::Value::String(value) => django_marker(value),
        _ => false,
    }
}

fn has_settings_option(args: &[String]) -> bool {
    let mut words = args.iter();
    while let Some(word) = words.next() {
        if word == "--" {
            break;
        }
        if word == "--ds" {
            return words.next().is_some_and(|value| !value.starts_with('-'));
        }
        if word
            .strip_prefix("--ds=")
            .is_some_and(|value| !value.is_empty())
        {
            return true;
        }
    }
    false
}
