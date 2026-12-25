use super::super::options::NameFilters;
use super::narrowings;
use std::collections::BTreeMap;

fn policies<'a>(pairs: &'a [(&'a str, NameFilters)]) -> BTreeMap<&'a str, NameFilters> {
    pairs.iter().copied().collect()
}

fn arguments(script: &str, pairs: &[(&str, NameFilters)]) -> Vec<String> {
    narrowings(script, &policies(pairs))
        .into_iter()
        .map(|hit| hit.argument)
        .collect()
}

fn widgets() -> Vec<(&'static str, NameFilters)> {
    vec![("widgets", NameFilters::Allow)]
}

fn reject() -> Vec<(&'static str, NameFilters)> {
    vec![("items", NameFilters::Reject)]
}

#[test]
fn plain_subshells_strip_syntax_parens_and_preserve_quoted_parens() {
    let allow = widgets();
    let reject = reject();
    assert_eq!(arguments("(vitest run a.test.ts)", &allow), ["a.test.ts"]);
    assert!(arguments("(cd web && vitest run --project widgets)", &allow).is_empty());
    assert_eq!(
        arguments("(cd web && vitest run a.test.ts --project widgets)", &allow),
        ["a.test.ts"]
    );
    assert_eq!(
        arguments("(cd web && vitest run -t smoke --project items)", &reject),
        ["smoke"]
    );
    assert_eq!(
        arguments("(vitest run --project items -t \"smoke)\")", &reject),
        ["smoke)"]
    );
    assert_eq!(
        arguments(
            "(cd web && vitest run --project items -t '(smoke)')",
            &reject
        ),
        ["(smoke)"]
    );
}

#[test]
fn command_substitutions_keep_flag_values_whole_and_scan_nested_runs() {
    let allow = widgets();
    assert!(arguments("vitest run --project widgets --shard $(echo 1/2)", &allow).is_empty());
    assert_eq!(
        arguments(
            "vitest run --project widgets --shard $(echo 1/2) a.test.ts",
            &allow
        ),
        ["a.test.ts"]
    );
    assert_eq!(
        arguments("out=$(vitest run --project widgets a.test.ts)", &allow),
        ["a.test.ts"]
    );
    assert!(arguments("echo '$(vitest run --project widgets a.test.ts)'", &allow).is_empty());
    assert!(arguments("vitest run --project widgets \"$(echo a.test.ts)\"", &allow).is_empty());
    assert!(arguments("vitest run --project widgets '${{ inputs.file }}'", &allow).is_empty());
    assert!(arguments("vitest() { echo hi; }", &allow).is_empty());
    assert_eq!(
        arguments("run_it() (vitest run --project widgets a.test.ts)", &allow),
        ["a.test.ts"]
    );
    assert!(arguments("vitest run --project widgets >\"$(date +%s).log\"", &allow).is_empty());
    assert_eq!(
        arguments(
            "vitest run --project widgets >\"$(date +%s).log\" a.test.ts",
            &allow
        ),
        ["a.test.ts"]
    );
    assert!(arguments("vitest run --project widgets > >(tee logs/v.log)", &allow).is_empty());
}

#[test]
fn backslash_escaped_spaces_keep_arguments_together() {
    let allow = widgets();
    let reject = reject();
    for script in [
        r"pnpm vitest run --project widgets --outputFile reports/my\ dir/a.json",
        r"pnpm vitest run --project widgets --exclude src/legacy\ code/x.test.ts",
        r"pnpm vitest run --project widgets --root ./My\ App/web",
    ] {
        assert!(arguments(script, &allow).is_empty(), "{script}");
    }
    assert_eq!(
        arguments(r"pnpm vitest run --project items -t renders\ form", &reject),
        ["renders form"]
    );
    assert_eq!(
        arguments(
            r"pnpm vitest run --project unit\ tests src/a.test.ts",
            &[("unit tests", NameFilters::Allow)]
        ),
        ["src/a.test.ts"]
    );
}

#[test]
fn nested_substitutions_preserve_lines_and_respect_depth_limit() {
    let allow = widgets();
    assert!(arguments(
        "echo $(echo $(echo $(echo $(echo $(vitest run a.test.ts)))))",
        &allow
    )
    .is_empty());
    let hits = narrowings(
        "echo a\nout=$(\n  vitest run --project widgets a.test.ts\n)",
        &policies(&allow),
    );
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].line, 3);
    assert_eq!(hits[0].argument, "a.test.ts");
}
