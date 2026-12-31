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
    let read = |words: &dyn Fn(&str) -> Option<Vec<String>>| {
        let args = words("addopts");
        let settings = words("DJANGO_SETTINGS_MODULE")
            .is_some_and(|values| values.iter().any(|v| !v.is_empty()))
            || args.as_deref().is_some_and(has_settings_option);
        let mut disabled = false;
        let plugins = args.and_then(|args| plugins(args, &mut disabled));
        let django = settings
            || plugins.iter().flatten().any(|name| {
                matches!(name.as_str(), "pytest_django" | "pytest-django")
                    || name.starts_with("pytest_django.")
            });
        Options {
            django: django && !disabled,
            plugins,
            testpaths: words("testpaths").unwrap_or_default(),
        }
    };
    if path.extension()?.to_str()? == "toml" {
        let config: toml::Value = toml::from_str(text).ok()?;
        Some(read(&|key| toml_options(&config, key)))
    } else {
        let mut ini = configparser::ini::Ini::new();
        ini.set_multiline(true);
        ini.read(text.to_owned()).ok()?;
        Some(read(&|key| {
            let options = ini
                .get("pytest", key)
                .or_else(|| ini.get("tool:pytest", key));
            shlex::split(&options.unwrap_or_default())
        }))
    }
}

fn plugins(args: Vec<String>, django_disabled: &mut bool) -> Option<Vec<String>> {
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
        if plugin == "no:django" {
            *django_disabled = true;
        } else if !plugin.is_empty() && !plugin.starts_with("no:") {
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
