use oxc_ast::ast::Expression;
use std::collections::BTreeSet;

pub(in super::super) enum WranglerEnv<'a> {
    Default,
    Static(String),
    Dynamic(&'a Expression<'a>),
}

#[derive(Debug, PartialEq, Eq)]
pub(in super::super) enum ParsedMains {
    Ok(Vec<String>),
    Invalid,
}

pub(in super::super) fn parse_mains(source: &str, ext: &str, env: &WranglerEnv<'_>) -> ParsedMains {
    match ext {
        "json" | "jsonc" => {
            let parsed = jsonc_parser::parse_to_serde_value::<Option<serde_json::Value>>(
                source,
                &crate::config::jsonc_parse_options(),
            );
            let Ok(Some(value)) = parsed else {
                return ParsedMains::Invalid;
            };
            extract_json_mains(&value, env)
        }
        "toml" => match toml::from_str::<toml::Value>(source) {
            Ok(value) => extract_toml_mains(&value, env),
            Err(_) => ParsedMains::Invalid,
        },
        _ => ParsedMains::Invalid,
    }
}

fn extract_json_mains(value: &serde_json::Value, env: &WranglerEnv<'_>) -> ParsedMains {
    let Some(root) = value.as_object() else {
        return ParsedMains::Invalid;
    };
    match env {
        WranglerEnv::Default => opt_str_json(root.get("main")),
        WranglerEnv::Static(name) => {
            let env_main = root
                .get("env")
                .and_then(|e| e.get(name))
                .and_then(|e| e.get("main"));
            opt_str_json(env_main.or_else(|| root.get("main")))
        }
        WranglerEnv::Dynamic(_) => {
            let mut mains = BTreeSet::new();
            if let Some(m) = root.get("main").and_then(|v| v.as_str()) {
                mains.insert(m.to_owned());
            }
            if let Some(envs) = root.get("env").and_then(|e| e.as_object()) {
                for entry in envs.values() {
                    if let Some(m) = entry.get("main").and_then(|v| v.as_str()) {
                        mains.insert(m.to_owned());
                    }
                }
            }
            ParsedMains::Ok(mains.into_iter().collect())
        }
    }
}

fn extract_toml_mains(value: &toml::Value, env: &WranglerEnv<'_>) -> ParsedMains {
    let Some(root) = value.as_table() else {
        return ParsedMains::Invalid;
    };
    match env {
        WranglerEnv::Default => opt_str_toml(root.get("main")),
        WranglerEnv::Static(name) => {
            let env_main = root
                .get("env")
                .and_then(|e| e.get(name))
                .and_then(|e| e.get("main"));
            opt_str_toml(env_main.or_else(|| root.get("main")))
        }
        WranglerEnv::Dynamic(_) => {
            let mut mains = BTreeSet::new();
            if let Some(m) = root.get("main").and_then(|v| v.as_str()) {
                mains.insert(m.to_owned());
            }
            if let Some(envs) = root.get("env").and_then(|e| e.as_table()) {
                for entry in envs.values() {
                    if let Some(m) = entry.get("main").and_then(|v| v.as_str()) {
                        mains.insert(m.to_owned());
                    }
                }
            }
            ParsedMains::Ok(mains.into_iter().collect())
        }
    }
}

fn opt_str_json(value: Option<&serde_json::Value>) -> ParsedMains {
    match value {
        None => ParsedMains::Ok(Vec::new()),
        Some(v) => v.as_str().map_or(ParsedMains::Invalid, |s| {
            ParsedMains::Ok(vec![s.to_owned()])
        }),
    }
}

fn opt_str_toml(value: Option<&toml::Value>) -> ParsedMains {
    match value {
        None => ParsedMains::Ok(Vec::new()),
        Some(v) => v.as_str().map_or(ParsedMains::Invalid, |s| {
            ParsedMains::Ok(vec![s.to_owned()])
        }),
    }
}
