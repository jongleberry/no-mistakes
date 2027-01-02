use super::{resolve_config_path, Framework, NoMistakesConfig, Target};
use crate::integration_tests::project_config::config_values_from_visible;
use no_mistakes_actions_engine::shell_words::{commands, Word};
use std::path::Path;

pub(super) fn contract(target: &Target, config: &NoMistakesConfig) -> Option<&'static str> {
    let tests = &config.tests.playwright;
    if tests.configs.is_some() {
        let visible = target.visible_paths.paths_for(&target.root);
        let configs = config_values_from_visible(
            &target.root,
            Framework::Playwright,
            tests.configs.as_ref(),
            visible.as_ref().as_slice(),
        );
        if configs
            .iter()
            .any(|raw| resolve_config_path(&target.root, raw) == target.abs_file)
        {
            return Some("playwright-config");
        }
    }
    super::next::manifests(target).find_map(|manifest| script_contract(target, &manifest))
}

fn script_contract(target: &Target, manifest: &Path) -> Option<&'static str> {
    let package = target.sources.parse_json_path(manifest).ok()?;
    let root = manifest.parent()?;
    let scripts = package["scripts"].as_object()?;
    for script in scripts.values().filter_map(|value| value.as_str()) {
        let mut cwd = root.to_path_buf();
        for command in commands(script).commands {
            let words = command.as_slice();
            if let [cd, dir] = words {
                if cd.text == "cd" {
                    if dir.dynamic {
                        break;
                    }
                    cwd = resolve_config_path(&cwd, &dir.text);
                    continue;
                }
            }
            if let Some(reason) = selected(target, &cwd, words) {
                return Some(reason);
            }
        }
    }
    None
}

fn selected(target: &Target, cwd: &Path, words: &[Word]) -> Option<&'static str> {
    let mut args = words
        .iter()
        .skip_while(|w| w.text.contains('='))
        .map(|w| w.text.as_str())
        .peekable();
    let mut tool = args.next()?;
    if tool == "npm" && args.peek() != Some(&"exec") {
        return None;
    }
    if matches!(tool, "pnpm" | "yarn" | "bun" | "npx" | "bunx" | "npm") {
        args.next_if_eq(&"exec");
        args.next_if_eq(&"--");
        tool = args.next()?;
    }
    let (reason, short) = match tool {
        "playwright" if args.next()? == "test" => ("playwright-config", "-c"),
        "commitlint" => ("commitlint-config", "-g"),
        "depcruise" | "dependency-cruise" | "dependency-cruiser" => {
            ("dependency-cruiser-config", "-c")
        }
        _ => return None,
    };
    let mut explicit = None;
    let mut directory = cwd.to_path_buf();
    while let Some(arg) = args.next() {
        if arg == "--" {
            break;
        }
        if tool == "commitlint" && (arg == "--cwd" || arg == "-d") {
            directory = resolve_config_path(cwd, args.next()?);
        } else if arg == "--config" || arg == short {
            explicit = Some(args.next()?);
        } else if let Some(path) = arg.strip_prefix("--config=") {
            explicit = Some(path);
        }
    }
    let selected = if let Some(path) = explicit {
        let path = resolve_config_path(&directory, path);
        if tool == "playwright" && !target.visible_files().contains(&path) {
            playwright(target, &path)?
        } else {
            path
        }
    } else if tool == "playwright" {
        playwright(target, cwd)?
    } else if tool == "commitlint" {
        commitlint_discovered(target, &directory)?
    } else {
        return None;
    };
    (selected == target.abs_file).then_some(reason)
}

// Default discovery stops when the package manifest configures commitlint,
// since the tool then ignores config files.
fn commitlint_discovered(target: &Target, directory: &Path) -> Option<std::path::PathBuf> {
    let manifest = directory.join("package.json");
    if target.visible_files().contains(&manifest)
        && target
            .sources
            .parse_json_path(&manifest)
            .is_ok_and(|package| !package["commitlint"].is_null())
    {
        return None;
    }
    COMMITLINT
        .iter()
        .map(|name| directory.join(name))
        .find(|path| target.visible_files().contains(path))
}

// Search only after a script invokes the tool, in its working directory and
// in loader order. A higher-priority config shadows later candidates.
fn playwright(target: &Target, dir: &Path) -> Option<std::path::PathBuf> {
    ["ts", "js", "mts", "mjs", "cts", "cjs"]
        .iter()
        .map(|ext| dir.join(format!("playwright.config.{ext}")))
        .find(|path| target.visible_files().contains(path))
}

const COMMITLINT: &[&str] = &[
    ".commitlintrc",
    ".commitlintrc.json",
    ".commitlintrc.yaml",
    ".commitlintrc.yml",
    ".commitlintrc.js",
    ".commitlintrc.cjs",
    ".commitlintrc.mjs",
    "commitlint.config.js",
    "commitlint.config.cjs",
    "commitlint.config.mjs",
    ".commitlintrc.ts",
    ".commitlintrc.cts",
    ".commitlintrc.mts",
    "commitlint.config.ts",
    "commitlint.config.cts",
    "commitlint.config.mts",
];
