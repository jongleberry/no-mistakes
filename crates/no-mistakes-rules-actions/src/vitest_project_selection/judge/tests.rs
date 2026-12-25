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

fn described(script: &str, pairs: &[(&str, NameFilters)]) -> Vec<String> {
    narrowings(script, &policies(pairs))
        .into_iter()
        .map(|hit| format!("{}:{}:{}", hit.project, hit.flag, hit.argument))
        .collect()
}

#[test]
fn file_positionals_are_rejected_and_flags_are_not() {
    let policies = widgets();
    assert_eq!(
        arguments(
            "pnpm exec vitest run --project widgets src/widgets.test.ts",
            &policies
        ),
        ["src/widgets.test.ts"]
    );
    assert!(arguments("pnpm exec vitest run --project widgets", &policies).is_empty());
    assert!(arguments("vitest run --project widgets --reporter=dot", &policies).is_empty());
    assert!(arguments(
        "pnpm exec vitest run --project widgets --config vitest.config.ts",
        &policies
    )
    .is_empty());
    assert!(arguments("pnpm exec vitest run --project widgets widgets", &policies).is_empty());
    assert!(arguments(
        "pnpm exec vitest run --project orders src/orders.test.ts",
        &policies
    )
    .is_empty());
    assert!(arguments("node scripts/build.mjs src/widgets.test.ts", &policies).is_empty());
}

#[test]
fn value_flags_are_not_file_filters() {
    let policies = widgets();
    let scripts = [
        "pnpm exec vitest run --project widgets --root ./apps/web",
        "pnpm exec vitest run --project widgets -r ./apps/web",
        "pnpm exec vitest run --project widgets -r=./apps/web",
        "pnpm exec vitest run --project widgets --workspace ./vitest.workspace.ts",
        "pnpm exec vitest run --project widgets --exclude 'src/legacy/**'",
        "pnpm exec vitest run --project widgets --coverage.include 'src/**'",
        "pnpm exec vitest run --project widgets --coverage.exclude 'src/**/*.snap'",
        "pnpm exec vitest run --project widgets --cacheDir .vitest/cache",
        "pnpm exec vitest run --project widgets --outputFile reports/widgets.xml",
        "pnpm exec vitest run --project widgets --outputFile.junit reports/widgets.xml",
        "pnpm exec vitest run --project widgets --setupFiles ./src/setup.ts",
        "pnpm exec vitest run --project widgets --changed origin/main",
        "pnpm exec vitest run --project widgets --root=./apps/web --workspace=./vitest.workspace.ts --coverage.include='src/**' --outputFile.junit=reports/widgets.xml",
        "pnpm exec vitest run --project widgets --root",
        "pnpm exec vitest run --project widgets --changed",
    ];
    assert!(!scripts.is_empty());
    for script in scripts {
        assert!(arguments(script, &policies).is_empty(), "{script}");
    }
    assert_eq!(
        arguments(
            "pnpm exec vitest run --project widgets --root ./apps/web src/widgets.test.ts",
            &policies
        ),
        ["src/widgets.test.ts"]
    );
    assert_eq!(
        arguments(
            "pnpm exec vitest run --project widgets --changed origin/main src/widgets.test.ts",
            &policies
        ),
        ["src/widgets.test.ts"]
    );
    assert_eq!(
        arguments(
            "pnpm exec vitest run --project widgets --coverage src/widgets.test.ts",
            &policies
        ),
        ["src/widgets.test.ts"]
    );
    assert_eq!(
        arguments(
            "pnpm exec vitest run --project widgets --coverage.include='src/**' src/widgets.test.ts",
            &policies
        ),
        ["src/widgets.test.ts"]
    );
    assert_eq!(
        arguments(
            "pnpm exec vitest run --project widgets --outputFile.junit=reports/widgets.xml src/items.test.ts",
            &policies
        ),
        ["src/items.test.ts"]
    );
}

#[test]
fn name_filters_follow_the_project_policy() {
    let reject = reject();
    assert_eq!(
        arguments("pnpm exec vitest run --project items items", &reject),
        ["items"]
    );
    assert_eq!(
        arguments("pnpm exec vitest run --project items -t items", &reject),
        ["items"]
    );
    assert_eq!(
        arguments("vitest run --project=items src/items.test.ts", &reject),
        ["src/items.test.ts"]
    );
    assert!(arguments(
        "pnpm --filter widgets exec vitest run --project widgets",
        &widgets()
    )
    .is_empty());
    assert_eq!(
        arguments(
            "echo ok && pnpm exec vitest run --project widgets src/widgets.test.ts",
            &widgets()
        ),
        ["src/widgets.test.ts"]
    );
    assert!(arguments(
        "pnpm exec vitest run --project widgets $WIDGETS",
        &widgets()
    )
    .is_empty());
    assert!(arguments(
        "pnpm exec vitest run --project widgets # src/widgets.test.ts",
        &widgets()
    )
    .is_empty());
}

#[test]
fn wrappers_quotes_and_bare_files_follow_the_command() {
    let allow = widgets();
    let reject = reject();
    let file = ["src/widgets.test.ts"];
    assert_eq!(
        arguments(
            "( { vitest run --project widgets src/widgets.test.ts; } )",
            &allow
        ),
        file
    );
    assert_eq!(
        arguments(
            "pnpm -- vitest run --project widgets src/widgets.test.ts",
            &allow
        ),
        file
    );
    assert!(arguments("pnpm exec node", &allow).is_empty());
    assert!(arguments("pnpm --filter widgets", &allow).is_empty());
    assert_eq!(
        arguments(
            "sudo -n vitest run --project widgets src/widgets.test.ts",
            &allow
        ),
        file
    );
    for script in [
        "npm --prefix widgets exec vitest run --project widgets src/widgets.test.ts",
        "npx -p vitest vitest run --project widgets src/widgets.test.ts",
        "yarn --cwd widgets exec vitest run --project widgets src/widgets.test.ts",
        "bun --filter widgets x vitest run --project widgets src/widgets.test.ts",
        "bunx --cwd widgets vitest run --project widgets src/widgets.test.ts",
    ] {
        assert_eq!(arguments(script, &allow), file, "{script}");
    }
    assert_eq!(
        arguments(
            ";; vitest run --project widgets \\\nsrc/wid\\gets.test.ts",
            &allow
        ),
        ["src/wid\\gets.test.ts"]
    );
    assert_eq!(
        arguments(
            ";; vitest run --project widgets \\\nsrc/widgets.test.ts",
            &allow
        ),
        file
    );
    assert!(arguments("vitest \\", &allow).is_empty());
    assert_eq!(
        arguments(
            "vitest run --project widgets 'src/widgets.test.ts\n'",
            &allow
        ),
        ["src/widgets.test.ts\n"]
    );
    assert_eq!(
        arguments(
            "vitest run --project widgets \"src/widgets.test.ts\n\"",
            &allow
        ),
        ["src/widgets.test.ts\n"]
    );
    assert!(arguments("vitest run --project widgets \"src/$WIDGETS\"", &allow).is_empty());
    assert!(arguments("vitest run --project items -t=", &reject).is_empty());
    assert!(arguments("vitest run --project items -t", &reject).is_empty());
    assert!(arguments("vitest run --project", &allow).is_empty());
    assert_eq!(
        arguments("vitest run --project widgets widgets.test.ts", &allow),
        ["widgets.test.ts"]
    );
}

#[test]
fn launchers_quotes_and_name_filters_follow_the_command() {
    let allow = widgets();
    let reject = reject();
    assert_eq!(
        described(
            "vitest run --project items --testNamePattern orders",
            &reject
        ),
        ["items:true:orders"]
    );
    assert_eq!(
        described("vitest run --project items -t=orders", &reject),
        ["items:true:orders"]
    );
    assert_eq!(
        described(
            "vitest run --project widgets -- src/widgets.test.ts",
            &allow
        ),
        ["widgets:false:src/widgets.test.ts"]
    );
    assert_eq!(
        described("vitest --foo src/widgets.test.ts --project widgets", &allow),
        ["widgets:false:src/widgets.test.ts"]
    );
    assert!(described("vitest run --project widgets --dir src/widgets", &allow).is_empty());
    assert!(described("vitest run --project widgets --config", &allow).is_empty());
    assert_eq!(
        described(
            "sudo env FOO=bar pnpm run vitest --project widgets src/widgets.test.ts",
            &allow
        ),
        ["widgets:false:src/widgets.test.ts"]
    );
    assert!(described(
        "pnpm run test --project widgets src/widgets.test.ts",
        &allow
    )
    .is_empty());
    assert_eq!(
        described(
            "echo a | pnpm exec vitest run --project widgets 'src/widgets.test.ts'",
            &allow
        ),
        ["widgets:false:src/widgets.test.ts"]
    );
    let both = [
        ("widgets", NameFilters::Allow),
        ("items", NameFilters::Reject),
    ];
    assert_eq!(
        described(
            "vitest run --project widgets --project items src/widgets.test.ts orders",
            &both
        ),
        ["widgets:false:src/widgets.test.ts", "items:false:orders"]
    );
}

#[test]
fn dynamic_flag_values_stay_judgeable() {
    let allow = widgets();
    let file = ["src/widgets.test.ts"];
    for script in [
        "vitest run --project widgets src/widgets.test.ts --shard ${{ matrix.shard }}",
        "vitest run --project widgets src/widgets.test.ts --shard=${{ matrix.shard }}",
        "vitest run --project widgets src/widgets.test.ts --shard \"${{ matrix.shard }}\"",
        "vitest run --project widgets src/widgets.test.ts --shard \"$CI_SHARD\"",
        "vitest run --project widgets src/widgets.test.ts --config \"$CONFIG\"",
        "vitest run --project widgets src/widgets.test.ts --outputFile \"$OUT\"",
    ] {
        assert_eq!(arguments(script, &allow), file, "{script}");
    }
    assert!(arguments(
        "vitest run --project widgets $WIDGETS --shard \"$CI_SHARD\"",
        &allow
    )
    .is_empty());
    assert!(arguments(
        "vitest run --project widgets --custom $VALUE src/widgets.test.ts",
        &allow
    )
    .is_empty());
    assert!(arguments(
        "vitest run --project \"$PROJECT\" src/widgets.test.ts",
        &allow
    )
    .is_empty());
    assert!(arguments(
        "vitest run --project \"$PROJECT\" --custom=keep src/widgets.test.ts",
        &allow
    )
    .is_empty());
    assert_eq!(
        arguments(
            "vitest run --project items --shard=${{ matrix.shard }} items",
            &reject()
        ),
        ["items"]
    );
}

#[test]
fn shell_keywords_and_package_launchers_reach_vitest() {
    let allow = widgets();
    let file = ["src/widgets.test.ts"];
    for script in [
        "if true; then vitest run --project widgets src/widgets.test.ts; fi",
        "while true; do vitest run --project widgets src/widgets.test.ts; done",
        "if false; then true; else vitest run --project widgets src/widgets.test.ts; fi",
        "pnpm dlx vitest run --project widgets src/widgets.test.ts",
        "yarn dlx vitest run --project widgets src/widgets.test.ts",
        "pnpm exec ./scripts/with-env vitest run --project widgets src/widgets.test.ts",
        "npx ./scripts/with-env vitest run --project widgets src/widgets.test.ts",
    ] {
        assert_eq!(arguments(script, &allow), file, "{script}");
    }
    assert!(arguments("pnpm test -- --project widgets src/widgets.test.ts", &allow).is_empty());
    assert!(arguments(
        "pnpm run test -- --project widgets src/widgets.test.ts",
        &allow
    )
    .is_empty());
}

#[test]
fn omitted_projects_and_literal_flag_values_follow_the_policy() {
    let allow = widgets();
    let reject = reject();
    assert_eq!(
        arguments("vitest run src/widgets.test.ts", &allow),
        ["src/widgets.test.ts"]
    );
    assert!(arguments("vitest run", &allow).is_empty());
    assert!(arguments("vitest run --project orders src/orders.test.ts", &allow).is_empty());
    assert!(arguments("vitest run --project items --silent false", &reject).is_empty());
    assert!(arguments(
        "vitest run --project items --coverage.thresholds.lines 80",
        &reject
    )
    .is_empty());
    assert_eq!(
        arguments(
            "vitest run --project items --silent src/items.test.ts",
            &reject
        ),
        ["src/items.test.ts"]
    );
    assert_eq!(
        arguments(
            "vitest run --project items --coverage.thresholds.lines 80 items",
            &reject
        ),
        ["items"]
    );
}

#[test]
fn numbers_inline_flags_and_a_second_dash_stay_judgeable() {
    let allow = widgets();
    let reject = reject();
    let file = ["src/widgets.test.ts"];
    assert!(arguments("vitest run --project items --custom 80", &reject).is_empty());
    assert_eq!(
        arguments("vitest run --project items --custom 80 items", &reject),
        ["items"]
    );
    assert_eq!(
        arguments("vitest run --project items --custom 1.5 items", &reject),
        ["items"]
    );
    assert_eq!(
        arguments("vitest run --project items --custom 1.2.3", &reject),
        ["1.2.3"]
    );
    assert_eq!(
        arguments("vitest run --project items --custom .", &reject),
        ["."]
    );
    assert_eq!(
        arguments("vitest run --project items --bail true items", &reject),
        ["items"]
    );
    assert_eq!(
        arguments(
            "vitest run --project widgets -- -- src/widgets.test.ts",
            &allow
        ),
        file
    );
    assert_eq!(
        arguments(
            "vitest run --project widgets --custom=keep src/widgets.test.ts",
            &allow
        ),
        file
    );
    assert!(arguments(
        "vitest run --project widgets --custom=$VALUE src/widgets.test.ts",
        &allow
    )
    .is_empty());
    assert!(arguments("vitest run --project=$WIDGETS src/widgets.test.ts", &allow).is_empty());
    assert_eq!(
        arguments("vitest run --project= src/widgets.test.ts", &allow),
        file
    );
    assert_eq!(
        arguments(
            "vitest run --project items -t \"$NAME\" src/items.test.ts",
            &reject
        ),
        ["src/items.test.ts"]
    );
    assert_eq!(
        arguments(
            "vitest run --project items --testNamePattern \"$NAME\" items",
            &reject
        ),
        ["items"]
    );
}
