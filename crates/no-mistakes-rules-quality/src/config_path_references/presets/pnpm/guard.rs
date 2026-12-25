use regex::Regex;

pub(super) fn is_guarded(source: &str, pnpm_start: usize, path: &str) -> bool {
    if path.contains('*') || path.contains('?') || path.contains('{') {
        return false;
    }
    let normalized = path.trim_start_matches("./");
    let escaped = regex::escape(normalized);
    let directory = format!(r#"(?:\./)?{escaped}"#);
    let file = format!(r#"(?:\./)?{escaped}(?:/package\.json)?"#);
    let patterns = [
        format!(r#"\[\[?\s+-f\s+[\"']?{file}[\"']?\s*\]\]?"#),
        format!(r#"\[\[?\s+-d\s+[\"']?{directory}[\"']?\s*\]\]?"#),
        format!(r#"test\s+-f\s+[\"']?{file}[\"']?"#),
        format!(r#"test\s+-d\s+[\"']?{directory}[\"']?"#),
    ];
    patterns.iter().any(|pattern| {
        let guard = Regex::new(pattern).expect("pnpm filter guard pattern is valid");
        let guarded = guard.find_iter(&source[..pnpm_start]).any(|matched| {
            let after_guard = &source[matched.end()..pnpm_start];
            after_guard.trim().trim_end_matches('\\').trim() == "&&"
                || (source[..matched.start()].trim_end().ends_with("if")
                    && after_guard.contains("then")
                    && !after_guard.contains("fi"))
        });
        guarded
    })
}
