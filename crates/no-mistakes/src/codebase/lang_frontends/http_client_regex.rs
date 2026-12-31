use regex::Regex;
use std::sync::OnceLock;

pub(super) fn python() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"(?x)\b(?:requests|httpx)\.(?:get|post|put|patch|delete|head|options)\(\s*(?:"([^"\\?]+(?:\?(?:[^"\\]|\\.)*)?)"|'([^'\\?]+(?:\?(?:[^'\\]|\\.)*)?)')\s*[,)]"#,
        )
        .expect("python client")
    })
}

pub(super) fn go_context_tokens() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#""(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|`[^`]*`|[()\[\]{},'"`]"#)
            .expect("go context tokens")
    })
}

pub(super) fn ruby() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"\b(?:Faraday|HTTParty|RestClient)\.(?:get|post|put|patch|delete)\(\s*(?:"([^"\\?]+(?:\?(?:[^"\\]|\\.)*)?)"|'([^'\\?]+(?:\?(?:[^'\\]|\\.)*)?)')\s*[,)]"#,
        )
        .expect("ruby client")
    })
}

pub(super) fn ruby_bare() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"\b(?:Faraday|HTTParty|RestClient)\.(?:get|post|put|patch|delete)[ \t]+(?:"([^"\\?]+(?:\?(?:[^"\\]|\\.)*)?)"|'([^'\\?]+(?:\?(?:[^'\\]|\\.)*)?)')[ \t]*(?:[,;]|\r?\n|$)"#,
        )
        .expect("ruby client without parentheses")
    })
}

pub(super) fn ruby_net() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"\bNet::HTTP\.get\(\s*URI\(\s*(?:"([^"\\?]+(?:\?(?:[^"\\]|\\.)*)?)"|'([^'\\?]+(?:\?(?:[^'\\]|\\.)*)?)')\s*\)\s*[,)]"#)
            .expect("net http")
    })
}

pub(super) fn php() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"\bHttp::(get|post|put|patch|delete)\(\s*(?:"([^"\\?]+(?:\?(?:[^"\\]|\\.)*)?)"|'([^'\\?]+(?:\?(?:[^'\\]|\\.)*)?)')\s*[,)]"#,
        )
        .expect("laravel http")
    })
}

pub(super) fn php_request() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"->request\(\s*['"](GET|POST|PUT|PATCH|DELETE|HEAD|OPTIONS)['"]\s*,\s*(?:"([^"\\?]+(?:\?(?:[^"\\]|\\.)*)?)"|'([^'\\?]+(?:\?(?:[^'\\]|\\.)*)?)')\s*[,)]"#,
        )
        .expect("php request")
    })
}

pub(super) fn jvm() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"(?x)
            \.(getForObject|getForEntity|postForObject|postForEntity|exchange)\(\s*
                (?:"([^"]+)"|URI\.create\(\s*"([^"]+)"\s*\))\s*[,)]
            |\.uri\(\s*"([^"]+)"\s*[,)]
            "#,
        )
        .expect("jvm client")
    })
}

pub(super) fn elixir() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"\b(?:HTTPoison|Req|Tesla)\.(?:get|post|put|patch|delete)!?\(\s*"([^"]+)"\s*[,)]"#,
        )
        .expect("elixir client")
    })
}
