use super::super::tests::fixture;
use super::super::types::Options;
use super::{effective_story_patterns, extract_storybook_story_patterns, project_relative_pattern};
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::config::v2::schema::StringOrList;
use std::path::Path;

#[test]
fn storybook_config_pattern_parser_handles_supported_shapes() {
    let patterns = extract_storybook_story_patterns(
        r#"
export default {
  stories: (
    async () => [
	      "../components/**/*.story.tsx",
	      123,
	      `../examples/**/*.stories.tsx`,
	      { directory: "../cards", files: "**/*.case.tsx" },
	      { directory: "../spread", ...extra },
	      { directory: "../defaults" },
	      { ["directory"]: "../ignored" },
    ]
  ),
  parameters: {
    stories: ["../ignored/**/*.stories.tsx"],
  },
};
"#,
    );

    assert_eq!(
        patterns,
        vec![
            "../components/**/*.story.tsx",
            "../examples/**/*.stories.tsx",
            "../cards/**/*.case.tsx",
            "../spread/**/*.@(mdx|stories.@(js|jsx|mjs|ts|tsx))",
            "../defaults/**/*.@(mdx|stories.@(js|jsx|mjs|ts|tsx))",
        ]
    );

    let define_config_patterns = extract_storybook_story_patterns(
        r#"
const config = { stories: ["../config/**/*.stories.tsx"] };
const unrelated = { stories: ["../ignored/**/*.stories.tsx"] };
export default defineConfig(config);
"#,
    );
    assert_eq!(define_config_patterns, vec!["../config/**/*.stories.tsx"]);

    let export_identifier_patterns = extract_storybook_story_patterns(
        r#"
const config = { stories: ["../identifier/**/*.stories.tsx"] };
export default config;
"#,
    );
    assert_eq!(
        export_identifier_patterns,
        vec!["../identifier/**/*.stories.tsx"]
    );

    let direct_call_patterns = extract_storybook_story_patterns(
        r#"
export default defineConfig({ stories: ["../direct-call/**/*.stories.tsx"] });
"#,
    );
    assert_eq!(
        direct_call_patterns,
        vec!["../direct-call/**/*.stories.tsx"]
    );

    let parenthesized_patterns = extract_storybook_story_patterns(
        r#"
export default defineConfig(({ stories: ["../parenthesized/**/*.stories.tsx"] }));
"#,
    );
    assert_eq!(
        parenthesized_patterns,
        vec!["../parenthesized/**/*.stories.tsx"]
    );

    let parenthesized_export_patterns = extract_storybook_story_patterns(
        r#"
export default ({ stories: ["../parenthesized-export/**/*.stories.tsx"] });
"#,
    );
    assert_eq!(
        parenthesized_export_patterns,
        vec!["../parenthesized-export/**/*.stories.tsx"]
    );

    let alias_patterns = extract_storybook_story_patterns(
        r#"
const config = { stories: ["../alias/**/*.stories.tsx"] };
const alias = config;
export default alias;
"#,
    );
    assert_eq!(alias_patterns, vec!["../alias/**/*.stories.tsx"]);

    let call_binding_patterns = extract_storybook_story_patterns(
        r#"
const config = defineConfig({ stories: ["../call-binding/**/*.stories.tsx"] });
export default config;
"#,
    );
    assert_eq!(
        call_binding_patterns,
        vec!["../call-binding/**/*.stories.tsx"]
    );

    let parenthesized_binding_patterns = extract_storybook_story_patterns(
        r#"
const config = ({ stories: ["../parenthesized-binding/**/*.stories.tsx"] });
export default config;
"#,
    );
    assert_eq!(
        parenthesized_binding_patterns,
        vec!["../parenthesized-binding/**/*.stories.tsx"]
    );

    for source in [
        r#"const { config } = setup(); export default {};"#,
        r#"const config = 1; export default config;"#,
        r#"const a = b; const b = a; export default a;"#,
        r#"export default defineConfig("not-object");"#,
        r#"export default function config() {}"#,
        r#"const unrelated = { stories: ["../ignored/**/*.stories.tsx"] };"#,
        r#"export default { ...extra, stories() {}, ["stories"]: ["../ignored/**/*.stories.tsx"] };"#,
    ] {
        assert!(extract_storybook_story_patterns(source).is_empty());
    }

    let function_patterns = extract_storybook_story_patterns(
        r#"
export default {
  stories: async function stories() {
    const ignored = "../ignored/**/*.stories.tsx";
    doSetup();
    return { directory: "../function", files: "*.docs.tsx" };
  },
};
"#,
    );
    assert_eq!(function_patterns, vec!["../function/*.docs.tsx"]);

    let expression_patterns = extract_storybook_story_patterns(
        r#"
export default {
  stories: () => "../expression/**/*.stories.tsx",
};
"#,
    );
    assert_eq!(expression_patterns, vec!["../expression/**/*.stories.tsx"]);

    assert!(extract_storybook_story_patterns("export default { stories: [").is_empty());
    assert!(extract_storybook_story_patterns(
        r#"
export default {
  stories: { files: "*.stories.tsx" },
};
"#
    )
    .is_empty());
    assert!(extract_storybook_story_patterns(
        r#"
export default {
  stories: makeStories(),
};
"#
    )
    .is_empty());
    assert!(extract_storybook_story_patterns(
        r#"
export default {
  stories: () => {},
};
"#
    )
    .is_empty());
    assert!(extract_storybook_story_patterns(
        r#"
export default {
  stories: () => {
    return;
  },
};
"#
    )
    .is_empty());
}

#[test]
fn config_helpers_cover_tsconfig_and_storybook_fallbacks() {
    let root = normalize_path(&fixture("covered"));
    let visible = no_mistakes_core::codebase::ts_source::discover_visible_paths(&root);
    let tsconfig = no_mistakes_core::codebase::ts_resolver::resolve_tsconfig_from_visible(
        Some(&root.join("tsconfig.json")),
        &root,
        &visible,
    )
    .unwrap();
    assert_eq!(tsconfig.dir, root);
    let discovered = no_mistakes_core::codebase::ts_resolver::resolve_tsconfig_from_visible(
        None, &root, &visible,
    )
    .unwrap();
    assert_eq!(discovered.dir, root);

    let mut missing = no_mistakes_core::config::v2::NoMistakesConfig::default();
    missing.tests.storybook.configs = Some(StringOrList::One(".storybook/missing.ts".to_string()));
    let missing_sources = no_mistakes_core::codebase::rules::source_store_for_files(&visible);
    let patterns = effective_story_patterns(
        &root,
        &root,
        &missing,
        &Options::default(),
        &missing_sources,
    );
    assert_eq!(patterns, vec!["**/*.stories.{ts,tsx,js,jsx}"]);

    let story_root = fixture("defaults");
    let config_path = story_root.join(".storybook/main.ts");
    let absolute_sources = no_mistakes_core::codebase::rules::source_store_for_files(
        std::slice::from_ref(&config_path),
    );
    let mut absolute = no_mistakes_core::config::v2::NoMistakesConfig::default();
    absolute.tests.storybook.configs =
        Some(StringOrList::One(config_path.to_string_lossy().to_string()));
    let patterns = effective_story_patterns(
        &story_root,
        &story_root,
        &absolute,
        &Options::default(),
        &absolute_sources,
    );
    assert_eq!(patterns, vec!["storybook/**/*.stories.tsx"]);

    let fallback_root = fixture("single-story-config");
    let fallback_config_path = fallback_root.join(".storybook/main.ts");
    let fallback_sources = no_mistakes_core::codebase::rules::source_store_for_files(
        std::slice::from_ref(&fallback_config_path),
    );
    let mut root_relative = no_mistakes_core::config::v2::NoMistakesConfig::default();
    root_relative.tests.storybook.configs =
        Some(StringOrList::One(".storybook/main.ts".to_string()));
    let patterns = effective_story_patterns(
        &fallback_root,
        &fallback_root.join("web"),
        &root_relative,
        &Options::default(),
        &fallback_sources,
    );
    assert_eq!(
        patterns,
        vec![format!(
            "{}/custom/**/*.examples.tsx",
            normalize_path(&fallback_root).to_string_lossy()
        )]
    );
}

#[test]
fn absolute_story_config_patterns_are_project_relative() {
    let root = fixture("defaults");
    let pattern = root.join("stories/**/*.stories.tsx");
    let relative =
        project_relative_pattern(&root, &root.join(".storybook"), &pattern.to_string_lossy());

    assert_eq!(relative, "stories/**/*.stories.tsx");
}

#[test]
fn story_patterns_keep_a_bracket_config_folder_literal() {
    let root = Path::new("/repo");
    let relative =
        |base: &str, pattern: &str| project_relative_pattern(root, Path::new(base), pattern);
    assert_eq!(
        relative("/repo/apps/[tenant]/.storybook", "../src/**/*.stories.tsx"),
        "apps/[[]tenant[]]/src/**/*.stories.tsx"
    );
    assert_eq!(
        relative("/repo/.storybook", "../src/[ab]/*.stories.tsx"),
        "src/[ab]/*.stories.tsx"
    );
}
