use super::*;
use no_mistakes_core::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::{Path, PathBuf};

// Output cases moved to cli_rra_snapshot_no_raw_ephemeral_port.

fn fixture(name: &str) -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/no-raw-ephemeral-port/fixture")
            .join(name),
    )
}

fn config(yaml: &str) -> NoMistakesConfig {
    NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str(yaml).unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn check_with_files_sources_and_deferred_suppression(
    root: &Path,
    cfg: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer: bool,
) -> Result<Vec<RuleFinding>> {
    diagnostics_with_files_and_sources(root, cfg, files, sources, defer).map(|d| d.findings)
}

fn check_with_files(
    root: &Path,
    cfg: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    core_rules::check_with_borrowed_source_store(root, cfg, files, |r, c, f, s| {
        diagnostics_with_files_and_sources(r, c, f, s, false).map(|d| d.findings)
    })
}

fn run_deferred(root: &Path, yaml: &str, defer_suppression: bool) -> Vec<RuleFinding> {
    let files = no_mistakes_core::codebase::ts_source::discover_files(root, &[]);
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    diagnostics_with_files_and_sources(root, &config(yaml), &files, &sources, defer_suppression)
        .unwrap()
        .findings
}

fn bind_lines(source: &str) -> Vec<usize> {
    python::scan_lines(source, &regex::Regex::new(python::BIND_PATTERN).unwrap())
}

#[test]
fn unreadable_file_reports_unanalyzable_input() {
    let root = fixture("pass");
    let path = root.join("missing.py");
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&[]);
    let opts = compile_options(Options::default()).unwrap();
    assert_eq!(
        scan::check_file(&root, &path, &opts, &sources, false)[0]
            .target
            .as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn bind_regex_accepts_whitespace_and_single_quotes() {
    assert_eq!(bind_lines("sock.bind(('127.0.0.1', 0))\n"), vec![1]);
    assert_eq!(bind_lines(". bind ( ( \"x\" , 0 ) )\n"), vec![1]);
    assert!(bind_lines("sock.bind((\"127.0.0.1\", 8080))\n").is_empty());
    assert!(bind_lines("sock.bind(0)\n").is_empty());
}

#[test]
fn bind_regex_accepts_python_integer_zero_literals() {
    for source in [
        "sock.bind((host, 0))\n",
        "sock.bind((host, 00))\n",
        "sock.bind((host, 0_0))\n",
        "sock.bind((host, 0x0))\n",
        "sock.bind((host, 0X0))\n",
        "sock.bind((host, 0o0))\n",
        "sock.bind((host, 0O0))\n",
        "sock.bind((host, 0b0))\n",
        "sock.bind((host, 0B0))\n",
        "sock.bind((\"::1\", 0x0, 0, 0))\n",
    ] {
        assert_eq!(bind_lines(source), vec![1], "{source}");
    }
    assert!(bind_lines("sock.bind((host, 0x1))\n").is_empty());
    assert!(bind_lines("sock.bind((host, 0o7))\n").is_empty());
    assert!(bind_lines("sock.bind((host, 0b1))\n").is_empty());
    assert!(bind_lines("sock.bind((host, 10))\n").is_empty());
    assert!(bind_lines("sock.bind((host, 0.0))\n").is_empty());
}

#[test]
fn bind_regex_accepts_non_literal_hosts() {
    assert_eq!(bind_lines("sock.bind((host, 0))\n"), vec![1]);
    assert_eq!(bind_lines("sock.bind((get_host(), 0))\n"), vec![1]);
    assert!(bind_lines("sock.bind((host, port))\n").is_empty());
}

#[test]
fn bind_regex_accepts_ipv6_four_tuples() {
    assert_eq!(bind_lines("sock.bind((\"::1\", 0, 0, 0))\n"), vec![1]);
    assert_eq!(bind_lines("sock.bind(('::1', 0, 0, 0))\n"), vec![1]);
    assert_eq!(bind_lines(".bind( ( '::1' , 0 , 0 , 0 ) )\n"), vec![1]);
    assert!(bind_lines("sock.bind((\"::1\", 8080, 0, 0))\n").is_empty());
}

#[test]
fn bind_regex_skips_comment_lines_but_keeps_command_strings() {
    assert!(bind_lines("# sock.bind((\"127.0.0.1\", 0))\n").is_empty());
    assert!(bind_lines("  // sock.bind((\"127.0.0.1\", 0))\n").is_empty());
    assert_eq!(
        bind_lines("command: python -c 's.bind((\"127.0.0.1\", 0))'\n"),
        vec![1]
    );
    assert_eq!(
        bind_lines("python -c 's.bind((\"0.0.0.0\", 0))'\n"),
        vec![1]
    );
}

#[test]
fn listen_numeric_zero_and_object_port_are_flagged() {
    assert_eq!(
        ast_lines(Path::new("server.ts"), "server.listen(0);\n"),
        vec![1]
    );
    assert_eq!(
        ast_lines(Path::new("server.ts"), "server.listen(0, '127.0.0.1');\n"),
        vec![1]
    );
    assert_eq!(
        ast_lines(Path::new("server.ts"), "server.listen({ port: 0 });\n"),
        vec![1]
    );
    assert_eq!(
        ast_lines(
            Path::new("server.ts"),
            "server.listen({ host: '127.0.0.1', port: 0 }, () => {});\n"
        ),
        vec![1]
    );
    assert_eq!(
        ast_lines(Path::new("server.ts"), "server.listen({ 'port': 0 });\n"),
        vec![1]
    );
    assert_eq!(
        ast_lines(Path::new("server.ts"), r#"server["listen"](0);"#),
        vec![1]
    );
    assert_eq!(
        ast_lines(Path::new("server.ts"), "server.listen(+0);\n"),
        vec![1]
    );
    assert_eq!(
        ast_lines(Path::new("server.ts"), "server.listen(-0);\n"),
        vec![1]
    );
    assert_eq!(
        ast_lines(Path::new("server.ts"), "server.listen({ port: -0 });\n"),
        vec![1]
    );
    assert_eq!(
        ast_lines(Path::new("server.ts"), "server.listen({ port: +0 });\n"),
        vec![1]
    );
}

#[test]
fn listen_non_literal_ports_are_ignored() {
    assert!(ast_lines(Path::new("server.ts"), "server.listen(8080);\n").is_empty());
    assert!(ast_lines(Path::new("server.ts"), "server.listen({ port: 8080 });\n").is_empty());
    assert!(ast_lines(Path::new("server.ts"), "server.listen(port);\n").is_empty());
    assert!(ast_lines(Path::new("server.ts"), "server.listen({ port });\n").is_empty());
    assert!(ast_lines(Path::new("server.ts"), "server.listen({ port: '0' });\n").is_empty());
    assert!(ast_lines(Path::new("server.ts"), "listen(0);\n").is_empty());
    assert!(ast_lines(Path::new("server.ts"), "server.listen({ ...opts });\n").is_empty());
    assert!(ast_lines(Path::new("server.py"), "server.listen(0);\n").is_empty());
}

#[test]
fn jsx_and_cjs_listen_zero_are_flagged() {
    assert_eq!(
        ast_lines(
            Path::new("app.tsx"),
            "export const A = () => { s.listen(0); return <div/> }\n"
        ),
        vec![1]
    );
    assert_eq!(
        ast_lines(Path::new("server.cjs"), "server.listen(0);\n"),
        vec![1]
    );
    assert_eq!(
        ast_lines(Path::new("app.jsx"), "server.listen(0);\n"),
        vec![1]
    );
}

#[test]
fn listen_ts_wrappers_are_unwrapped() {
    assert_eq!(
        ast_lines(Path::new("server.ts"), "server.listen(0 as number);\n"),
        vec![1]
    );
    assert_eq!(
        ast_lines(
            Path::new("server.ts"),
            "server.listen(0 satisfies number);\n"
        ),
        vec![1]
    );
    assert_eq!(
        ast_lines(Path::new("server.ts"), "server.listen((0));\n"),
        vec![1]
    );
    assert_eq!(
        ast_lines(Path::new("server.ts"), "server.listen(0!);\n"),
        vec![1]
    );
    assert_eq!(
        ast_lines(Path::new("server.ts"), "server.listen(<number>0);\n"),
        vec![1]
    );
    assert_eq!(
        ast_lines(
            Path::new("server.ts"),
            "server.listen({ port: 0 as number });\n"
        ),
        vec![1]
    );
    assert_eq!(
        ast_lines(
            Path::new("server.ts"),
            "server.listen({ ...opts, port: 0! });\n"
        ),
        vec![1]
    );
}

#[test]
fn empty_message_keeps_the_default() {
    let opts = compile_options(serde_yaml::from_str("message: \"\"\n").unwrap()).unwrap();
    assert_eq!(opts.message, DEFAULT_MESSAGE);
    let clone = Options::default();
    assert!(clone.include.is_empty());
    assert!(clone.allow.is_empty());
}

#[test]
fn default_include_covers_jsx() {
    let opts = compile_options(Options::default()).unwrap();
    assert!(opts.include.contains(&"**/*.jsx".to_string()));
}

#[test]
fn empty_file_list_is_silent() {
    let root = fixture("pass");
    let findings = check_with_files(&root, &config("{}"), &[]).unwrap();
    assert!(findings.is_empty());
}

#[test]
fn invalid_allow_glob_is_an_error() {
    let error = compile_options(serde_yaml::from_str("allow: [\"[\"]\n").unwrap())
        .err()
        .expect("invalid allow glob")
        .to_string();
    assert!(error.contains("no-raw-ephemeral-port allow"), "{error}");
}

#[test]
fn deferred_suppression_still_emits_disabled_file() {
    let findings = run_deferred(&fixture("disable"), "{}", true);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].file, "server.ts");
}

#[test]
fn next_line_disable_is_skipped_unless_deferred() {
    let root = fixture("next-line-disable");
    let path = root.join("server.ts");
    let sources =
        no_mistakes_core::codebase::rules::source_store_for_files(std::slice::from_ref(&path));
    let opts = compile_options(Options::default()).unwrap();
    assert!(scan::check_file(&root, &path, &opts, &sources, false).is_empty());
    assert_eq!(
        scan::check_file(&root, &path, &opts, &sources, true).len(),
        1
    );
}

#[test]
fn prefilter_preserves_fixture_findings() {
    let opts = compile_options(Options::default()).unwrap();
    for name in [
        "fail-python",
        "fail-listen",
        "fail-bun-serve",
        "pass-bun-serve",
        "fail-bun-binding",
        "pass-bun-binding",
        "fail-options-variable",
        "pass-options-variable",
        "fail-options-updates",
        "pass-options-updates",
        "pass",
        "allow",
        "disable",
    ] {
        let root = fixture(name);
        let files = no_mistakes_core::codebase::ts_source::discover_files(&root, &[]);
        let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
        for path in &files {
            let filtered = scan::check_file(&root, path, &opts, &sources, false);
            let unfiltered =
                scan::check_file_with_prefilter(&root, path, &opts, &sources, false, false);
            assert_eq!(filtered, unfiltered, "{}", path.display());
        }
    }
}

#[test]
fn prefilter_skips_files_without_bind_or_listen() {
    scan::BIND_PREFILTER_SKIPS.with(|skips| skips.set(0));
    scan::LISTEN_PREFILTER_SKIPS.with(|skips| skips.set(0));
    let root = fixture("pass");
    let opts = compile_options(Options::default()).unwrap();
    let py = root.join("plain.py");
    let ts = root.join("plain.ts");
    let sources =
        no_mistakes_core::codebase::rules::source_store_for_files(&[py.clone(), ts.clone()]);
    assert!(scan::check_file(&root, &py, &opts, &sources, false).is_empty());
    assert!(scan::check_file(&root, &ts, &opts, &sources, false).is_empty());
    assert!(
        scan::BIND_PREFILTER_SKIPS.with(|skips| skips.get()) >= 1,
        "Python files without bind must skip the tuple-bind regex"
    );
    assert!(
        scan::LISTEN_PREFILTER_SKIPS.with(|skips| skips.get()) >= 1,
        "JS/TS files without listen or a backslash must skip the AST scan"
    );
}

#[test]
fn allow_audit_tracks_overlaps_and_stale_entries() {
    let root = fixture("allow-audit");
    let findings = run_deferred(&root, "allow: ['dirty.py', '*dirty.py', 'clean.py']", false);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].rule, "unused-allow-entry");
    assert_eq!(findings[0].target.as_deref(), Some("clean.py"));
}

#[test]
fn allow_audit_is_silent_when_glob_scope_is_partial() {
    let root = fixture("allow-audit");
    let files = vec![root.join("clean.py")];
    let inventory = vec![root.join("clean.py"), root.join("dirty.py")];
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&inventory);
    let findings = check_with_files_sources_and_deferred_suppression(
        &root,
        &config("allow: ['*.py']"),
        &files,
        &sources,
        false,
    )
    .unwrap();
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn allow_audit_counts_findings_before_inline_suppression() {
    let findings = run_deferred(&fixture("allow-audit"), "allow: ['suppressed.py']", false);
    assert!(
        findings
            .iter()
            .all(|finding| finding.rule != "unused-allow-entry"),
        "{findings:?}"
    );
}

#[test]
fn allow_audit_is_silent_for_failed_reads() {
    let root = fixture("allow-audit");
    let files = vec![root.join("missing.py")];
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    let findings = check_with_files_sources_and_deferred_suppression(
        &root,
        &config("allow: ['missing.py']"),
        &files,
        &sources,
        false,
    )
    .unwrap();
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn allow_audit_is_silent_for_parse_failures() {
    let findings = run_deferred(&fixture("allow-audit"), "allow: ['broken.ts']", false);
    assert!(
        findings
            .iter()
            .all(|finding| finding.rule != "unused-allow-entry"),
        "{findings:?}"
    );
}

fn ast_lines(path: &Path, source: &str) -> Vec<usize> {
    ast::scan_lines_checked(path, source).0
}

fn locations(findings: Vec<RuleFinding>) -> Vec<(String, usize)> {
    findings.into_iter().map(|f| (f.file, f.line)).collect()
}

#[test]
fn literal_recall_deferred_suppression_retains_locations() {
    // Deferred callers apply the same suppression after aggregating rule reports.
    let findings = locations(run_deferred(&fixture("literal-recall"), "{}", true));
    let mut expected = vec![
        ("disabled.py".to_string(), 2),
        ("disabled.py".to_string(), 3),
        ("disabled.ts".to_string(), 2),
        ("disabled.ts".to_string(), 3),
    ];
    expected.extend([2, 3, 4, 5, 6, 7, 16, 18].map(|line| ("server.py".to_string(), line)));
    expected.extend(
        (2..=11)
            .chain([20, 22])
            .map(|line| ("server.ts".to_string(), line)),
    );
    assert_eq!(findings, expected);
}

#[test]
fn bun_binding_and_options_variable_edge_cases() {
    let ts = Path::new("server.ts");
    // Ambient TS declaration describes global Bun rather than shadowing it.
    assert_eq!(
        ast_lines(
            ts,
            "declare const Bun: { serve(o: { port: number }): void };\nBun.serve({ port: 0 });\n"
        ),
        vec![2]
    );
    // Aliasing globalThis still resolves to global Bun.
    assert_eq!(
        ast_lines(ts, "const g = globalThis;\ng.Bun.serve({ port: 0 });\n"),
        vec![2]
    );
    // Computed property mutation disqualifies options binding; non-object / empty args are ignored.
    assert!(ast_lines(
        ts,
        "const o = { port: 0 };\no['port'] = 3000;\nBun.serve(o);\nBun.serve();\nconst p = 0;\nBun.serve(p);\n"
    )
    .is_empty());
    // Cyclic aliases hit MAX_DEPTH safely without panicking or false-flagging.
    assert!(ast_lines(
        ts,
        "const a: any = b;\nconst b: any = a;\na.serve({ port: 0 });\nBun.serve(a);\nserver.listen(a);\n"
    )
    .is_empty());
    // Unrelated destructuring, method properties, non-ident assignment targets, and non-globalThis member.
    assert!(ast_lines(
        ts,
        "const { other } = Bun;\nother({ port: 0 });\ngetObj().Bun.serve({ port: 0 });\nconst [x] = [1];\nlet y;\ngetObj().port = 1;\n[y] = [2];\nBun.serve({ fetch() {}, port: 3000 });\n"
    )
    .is_empty());
    // Unresolved spread clears an earlier port: 0; resolved spread without port preserves it; later port decides.
    assert_eq!(
        ast_lines(
            ts,
            "const extra = { host: '127.0.0.1' };\nBun.serve({ port: 0, ...overrides });\nserver.listen({ port: 0, ...overrides });\nBun.serve({ port: 0, ...extra });\nBun.serve({ port: 0, ...overrides, port: 0 });\n"
        ),
        vec![4, 5]
    );
    assert!(ast_lines(
        ts,
        "const a = { port: 0 };\na.port++;\nBun.serve(a);\nconst b = { port: 0 };\n++b.port;\nserver.listen(b);\nconst c = { port: 0 };\nc.port += 1;\nBun.serve(c);\nconst d = { port: 0 };\nd['port'] += 1;\nserver.listen(d);\nlet x = 0;\nx++;\n"
    )
    .is_empty());
}
