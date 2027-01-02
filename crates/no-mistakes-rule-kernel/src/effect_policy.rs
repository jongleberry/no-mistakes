use serde::Deserialize;

pub const ENTRYPOINT_EFFECT_BARRIER_RULE_ID: &str = "entrypoint-effect-barrier";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Allowance {
    pub file: String,
    pub function: Option<String>,
    pub callee: Option<String>,
    pub line: Option<u32>,
}

pub const LANGUAGES: &[(&str, &[&str])] = &[
    ("python", &["py"]),
    ("go", &["go"]),
    ("rust", &["rs"]),
    ("rails", &["rb"]),
    ("php", &["php"]),
    ("java", &["java"]),
    ("kotlin", &["kt"]),
    ("elixir", &["ex", "exs"]),
    ("dart", &["dart"]),
    ("swift", &["swift"]),
    ("dotnet", &["cs"]),
];

pub fn known(language: &str) -> bool {
    LANGUAGES.iter().any(|(id, _)| *id == language)
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct QueryReachedPerItemOptions {
    pub effects: Vec<String>,
    pub allow: Vec<Allowance>,
    pub exempt_capped_cursor_page_reads: bool,
    pub check_recursion: bool,
    pub languages: Vec<String>,
}
