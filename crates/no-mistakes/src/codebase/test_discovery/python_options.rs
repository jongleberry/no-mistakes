//! Early pytest plugin imports and configured collection paths.
use std::path::Path;

#[derive(Default)]
pub(super) struct Options {
    pub(super) plugins: Option<Vec<String>>,
    pub(super) testpaths: Vec<String>,
}

pub(super) fn parse(path: &Path, text: &str) -> Option<Options> {
    let read = |words: &dyn Fn(&str) -> Option<Vec<String>>| Options {
        plugins: words("addopts").and_then(plugins),
        testpaths: words("testpaths").unwrap_or_default(),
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
