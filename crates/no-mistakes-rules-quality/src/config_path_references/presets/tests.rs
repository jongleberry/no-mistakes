use super::*;

/// The folders that are checked from the repository root.
fn root_folders(document: &serde_yaml::Value) -> Vec<String> {
    let folder = |filter| match filter {
        WorkspaceFilter::FromRoot(reference) => reference.value,
        _ => panic!("the folder can be judged"),
    };
    workspace_filters(document)
        .into_iter()
        .map(folder)
        .collect()
}

#[test]
fn workspace_filters_only_read_executable_yaml_run_scalars() {
    let workflow = include_str!(
        "../../../fixtures/config-path-references/pnpm-workspace-filters/.github/workflows/filters.yml"
    );
    let document = serde_yaml::from_str(workflow).unwrap();
    let values = root_folders(&document);
    assert_eq!(
        values,
        vec![
            "./env-wrapper",
            "./command-wrapper",
            "./unconditional",
            "./optional",
            "./packages/app",
            "./src/*",
            "./multiline"
        ]
    );
    assert!(matches_preset(
        "pnpm-workspace-filters",
        "action.yml",
        ".github/actions/setup/action.yml"
    ));
}

#[test]
fn workspace_filters_scope_guards_and_accept_continued_selectors() {
    let document = serde_yaml::from_str(
        r#"
jobs:
  check:
    steps:
      - run: |
          if [ -d ./packages/app ]; then pnpm install --filter ./packages/app...; fi
          pnpm install --filter \
            {./packages/app}...
          pnpm install --filter './src/*...'
"#,
    )
    .unwrap();
    let values = root_folders(&document);
    assert_eq!(values, vec!["./packages/app", "./src/*"]);
}

#[test]
fn oxlint_extract_skips_missing_and_non_relative_entries() {
    let document = serde_yaml::from_str(
        r#"
jsPlugins:
  - 1
  - specifier: eslint-plugin-oxlint
  - specifier: ./local-plugin.js
overrides:
  - env: {}
  - files: [1, "src/**/*.ts", "src/ok.ts"]
rules:
  1: ["warn"]
  no-alert: warn
  no-console:
    - warn
    - baseline:
        - 1
        - ["!negated.ts"]
        - ["src/keep.ts"]
"#,
    )
    .unwrap();
    let extracted = oxlint::extract(&document);
    let values: Vec<_> = extracted.into_iter().map(|item| item.value).collect();
    assert_eq!(
        values,
        vec!["./local-plugin.js", "src/ok.ts", "src/keep.ts"]
    );
    let empty = oxlint::extract(&serde_yaml::from_str("{}").unwrap());
    assert!(empty.is_empty());
}

#[test]
fn workspace_filters_distinguish_exact_conditional_guards_from_shell_prefixes() {
    let document = serde_yaml::from_str(
        r#"
jobs:
  check:
    steps:
      - run: |
          then pnpm install --filter ./after-then...
          env -i CI=1 pnpm install --filter ./env-options...
          CI=1 pnpm install --filter ./assignment-prefix...
          test -f ./guarded/package.json && pnpm install --filter ./guarded...
          if test -d "./if-guarded"; then env CI=1 pnpm install --filter ./if-guarded...; fi
          test -d ./unconditional; pnpm install --filter ./unconditional...
          test -d ./other && pnpm install --filter ./target...
          pnpm install --filter ./trailing-semicolon...;
          pnpm install --filter ./
          pnpm install --filter packages/missing-prefix
          pnpm install --filter '!./negated'
"#,
    )
    .unwrap();

    let values = root_folders(&document);

    assert_eq!(
        values,
        vec![
            "./after-then",
            "./env-options",
            "./assignment-prefix",
            "./unconditional",
            "./target",
            "./trailing-semicolon",
        ]
    );
}

#[test]
fn composite_action_filters_do_not_require_a_jobs_mapping() {
    let document = serde_yaml::from_str(
        r#"
runs:
  using: composite
  steps:
    - run: pnpm install --filter ./composite-action...
"#,
    )
    .unwrap();

    let values = root_folders(&document);
    assert_eq!(values, vec!["./composite-action"]);
}

#[test]
fn workspace_filter_checks_only_supplied_files() {
    let workflow = include_str!("../../../fixtures/config-path-references/pnpm-workspace-filters/.github/workflows/filters.yml");
    let document = serde_yaml::from_str(workflow).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let rel = ".github/workflows/filters.yml";
    let (mut findings, mut unread) = (Vec::new(), Vec::new());
    for filter in workspace_filters(&document).into_iter().take(2) {
        push_filter(
            root,
            &root.join(rel),
            rel,
            &["env-wrapper/package.json".into()],
            (&mut findings, &mut unread, &|_| None),
            filter,
        )
        .unwrap();
    }
    assert!(unread.is_empty());
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].target.as_deref(), Some("./command-wrapper"));
}

#[test]
fn closed_subshell_cd_does_not_leak_and_dynamic_names_folder_matches_path_rules() {
    let document = serde_yaml::from_str(
        r#"
jobs:
  check:
    steps:
      - run: (cd apps && echo hi) && pnpm --filter ./apps/gone build
      - run: (cd apps && pnpm --filter ./web build)
      - run: pnpm --filter '@acme/*{./apps/$APP}' build
      - run: pnpm --filter '{./apps/${{ matrix.app }}}' build
      - run: pnpm --filter '!./apps/$APP' build
      - run: pnpm --filter '${PACKAGE}' build
      - run: pnpm --filter '$PACKAGE' build
"#,
    )
    .unwrap();
    let filters = workspace_filters(&document);
    assert_eq!(filters.len(), 4, "expected 4 filters");
    assert!(matches!(
        &filters[0],
        WorkspaceFilter::FromRoot(reference) if reference.value == "./apps/gone"
    ));
    assert!(matches!(
        &filters[1],
        WorkspaceFilter::Elsewhere { reference, folder: Some(folder) }
            if reference.value == "./web" && folder == "apps"
    ));
    assert!(matches!(
        &filters[2],
        WorkspaceFilter::Dynamic { selector, .. } if selector == "@acme/*{./apps/$APP}"
    ));
    assert!(matches!(
        &filters[3],
        WorkspaceFilter::Dynamic { selector, .. } if selector.contains("./apps/")
    ));
}

#[test]
fn enclosed_subshell_substitution_and_quoted_scripts_drop_closing_delimiters() {
    let document = serde_yaml::from_str(
        r#"
jobs:
  check:
    steps:
      - run: (set -e; pnpm install --filter "./apps/web")
      - run: LIST=$(git fetch && pnpm ls --json --filter "./apps/web")
      - run: |
          docker run --rm node:22 bash -c "corepack enable && pnpm install --filter ./apps/web"
          echo done
      - run: (set -e; pnpm install --filter ./apps/web)
      - run: (cd apps && pnpm install --filter "./web")
      - run: LIST="$(git fetch && pnpm ls --json --filter "./apps/web")"
      - run: |
          docker run --rm node:22 bash -c "corepack enable && pnpm install --filter \"./apps/web\""
          echo done
      - run: |
          docker run --rm node:22 bash -c 'corepack enable && pnpm install --filter "./apps/web"'
          echo done
      - run: docker run --rm node:22 bash -c "(set -e; pnpm install --filter ./apps/web)"
      - run: (set -e; pnpm install --filter "./apps/(web)")
      - run: |
          # don't (break
          pnpm install --filter ./apps/web
      - run: |
          docker run --rm node:22 bash -c "corepack enable && pnpm install --filter ./apps/gone"
          echo done
"#,
    )
    .unwrap();
    let filters = workspace_filters(&document);
    assert_eq!(filters.len(), 12, "expected 12 filters");
    for index in [0, 1, 2, 3, 5, 6, 7, 8, 10] {
        assert!(
            matches!(&filters[index], WorkspaceFilter::FromRoot(r) if r.value == "./apps/web"),
            "filter {index} did not match ./apps/web"
        );
    }
    assert!(matches!(
        &filters[4],
        WorkspaceFilter::Elsewhere { reference, folder: Some(folder) }
            if reference.value == "./web" && folder == "apps"
    ));
    assert!(matches!(
        &filters[9],
        WorkspaceFilter::FromRoot(r) if r.value == "./apps/(web)"
    ));
    assert!(matches!(
        &filters[11],
        WorkspaceFilter::FromRoot(r) if r.value == "./apps/gone"
    ));
}

#[test]
fn closed_subshell_redirects_assignments_and_heredocs_keep_root_and_selectors() {
    let document = serde_yaml::from_str(
        r#"
jobs:
  check:
    steps:
      - run: |
          (cd apps && pnpm install > /dev/null)
          pnpm install --filter ./gone
      - run: |
          (cd apps && pnpm install 2>&1)
          pnpm install --filter ./gone
      - run: |
          (cd apps && make MODE=ci)
          pnpm install --filter ./gone
      - run: |
          (cd apps && make MODE=ci)
          pnpm install --filter ./web
      - run: |
          BODY="$(cat <<'EOF'
          Don't merge
          EOF
          )"
          pnpm install --filter './gone'
      - run: |
          BODY="$(cat <<'EOF'
          Don't merge
          EOF
          )"
          cat <<'EOF'
          It's ready
          EOF
          pnpm install --filter './gone'
      - run: |
          printf $'it\'s\n'
          cat <<'EOF'
          don't
          EOF
          pnpm install --filter './gone'
"#,
    )
    .unwrap();
    let filters = workspace_filters(&document);
    let values: Vec<_> = filters
        .iter()
        .map(|filter| match filter {
            WorkspaceFilter::FromRoot(reference) => reference.value.as_str(),
            _ => panic!("expected root filter"),
        })
        .collect();
    assert_eq!(
        values,
        vec!["./gone", "./gone", "./gone", "./web", "./gone", "./gone", "./gone"]
    );
}

#[test]
fn unlisted_value_options_dynamic_refs_and_quoted_cd_are_handled() {
    let document = serde_yaml::from_str(
        r#"
jobs:
  check:
    steps:
      - run: pnpm --lockfile-dir . --filter ./apps/gone build
      - run: pnpm -r build --filter ./gone
      - run: pnpm --filter="...{./apps/gone}[origin/${{ github.base_ref }}]" build
      - run: pnpm --filter="{.}[origin/${{ github.base_ref }}]" build
      - run: bash -c "cd apps && pnpm --filter ./web build"
      - run: cd "$(dirname "$f")" && pnpm --filter ./web build
      - run: cd apps/$(pick) && pnpm --filter ./web build
"#,
    )
    .unwrap();
    let filters = workspace_filters(&document);
    assert_eq!(filters.len(), 5, "expected 5 filters");
    assert!(matches!(
        &filters[0],
        WorkspaceFilter::FromRoot(r) if r.value == "./apps/gone"
    ));
    assert!(matches!(
        &filters[1],
        WorkspaceFilter::FromRoot(r) if r.value == "./apps/gone"
    ));
    assert!(matches!(
        &filters[2],
        WorkspaceFilter::Elsewhere { reference, folder: Some(folder) }
            if reference.value == "./web" && folder == "apps"
    ));
    assert!(matches!(
        &filters[3],
        WorkspaceFilter::Elsewhere { reference, folder: None } if reference.value == "./web"
    ));
    assert!(matches!(
        &filters[4],
        WorkspaceFilter::Elsewhere { reference, folder: None } if reference.value == "./web"
    ));
}

#[test]
fn dynamic_words_before_filter_route_to_dynamic_and_stay_scoped() {
    let document = serde_yaml::from_str(
        r#"
jobs:
  check:
    steps:
      - run: pnpm $FLAGS --filter ./apps/gone build
      - run: pnpm ${{ inputs.flags }} --filter ./apps/gone build
      - run: pnpm $FLAGS --filter '{./apps/gone}' build
      - run: pnpm --filter ./apps/gone $FLAGS build
      - run: pnpm $FLAGS --filter web build
      - run: pnpm $FLAGS run build --filter ./gone
"#,
    )
    .unwrap();
    let filters = workspace_filters(&document);
    assert_eq!(filters.len(), 4, "expected 4 filters");
    assert!(matches!(
        &filters[0],
        WorkspaceFilter::AfterDynamic { reference, before, .. }
            if reference.value == "./apps/gone" && before == "$FLAGS"
    ));
    assert!(matches!(
        &filters[1],
        WorkspaceFilter::AfterDynamic { reference, before, .. }
            if reference.value == "./apps/gone" && before == "${{inputs.flags}}"
    ));
    assert!(matches!(
        &filters[2],
        WorkspaceFilter::AfterDynamic { reference, before, .. }
            if reference.value == "./apps/gone" && before == "$FLAGS"
    ));
    assert!(matches!(
        &filters[3],
        WorkspaceFilter::FromRoot(r) if r.value == "./apps/gone"
    ));
}

#[test]
fn cd_inside_open_substitution_sets_starting_folder() {
    let document = serde_yaml::from_str(
        r#"
jobs:
  check:
    steps:
      - run: LIST=$(cd apps && pnpm ls -F ./web)
      - run: LIST="$(cd apps && pnpm ls -F ./web)"
      - run: echo $(cd apps && pnpm ls -F ./web)
      - run: echo "$(cd apps && pnpm ls -F ./web)"
      - run: LIST=`cd apps && pnpm ls -F ./web`
      - run: cd "$(dirname "$f")" && pnpm --filter ./web build
      - run: cd apps/$(pick) && pnpm --filter ./web build
"#,
    )
    .unwrap();
    let filters = workspace_filters(&document);
    assert_eq!(filters.len(), 7, "expected 7 filters");
    for (index, filter) in filters[..5].iter().enumerate() {
        assert!(
            matches!(
                filter,
                WorkspaceFilter::Elsewhere { reference, folder: Some(folder) }
                    if reference.value == "./web" && folder == "apps"
            ),
            "filter {index} did not resolve folder apps"
        );
    }
    for (index, filter) in filters[5..].iter().enumerate() {
        assert!(
            matches!(
                filter,
                WorkspaceFilter::Elsewhere { reference, folder: None } if reference.value == "./web"
            ),
            "closed substitution filter {index} should be unknown"
        );
    }
}

#[test]
fn extra_pnpm_boolean_flags_do_not_consume_script_name() {
    let document = serde_yaml::from_str(
        r#"
jobs:
  check:
    steps:
      - run: pnpm --filter ./apps/web --fail-if-no-match test --filter ./gone
      - run: pnpm --filter ./apps/web --no-fail-if-no-match test --filter ./gone
      - run: pnpm --filter ./apps/web --report-summary test --filter ./gone
      - run: pnpm --filter ./apps/web --sequential test --filter ./gone
      - run: pnpm --filter ./apps/web --include-workspace-root test --filter ./gone
      - run: pnpm --filter ./apps/web --reporter-hide-prefix test --filter ./gone
"#,
    )
    .unwrap();
    let filters = workspace_filters(&document);
    assert_eq!(filters.len(), 6, "expected 6 filters");
    for (index, filter) in filters.iter().enumerate() {
        assert!(
            matches!(filter, WorkspaceFilter::FromRoot(r) if r.value == "./apps/web"),
            "filter {index} leaked script --filter flag"
        );
    }
}
