use no_mistakes_rules_actions::shell_words::Word;

const SELECTOR_OPTIONS: [&str; 3] = ["--filter", "--filter-prod", "-F"];
const FOLDER_OPTIONS: [&str; 3] = ["--dir", "--prefix", "-C"];
/// Other options that take the next word as their value.
const VALUE_OPTIONS: &[&str] = &[
    "--changed-files-ignore-pattern",
    "--child-concurrency",
    "--loglevel",
    "--network-concurrency",
    "--registry",
    "--reporter",
    "--resume-from",
    "--store-dir",
    "--test-pattern",
    "--workspace-concurrency",
];
/// Commands that read their own options only up to the script or program name.
const RUNNERS: [&str; 3] = ["run", "run-script", "exec"];
/// Prefixes that another command follows.
const RECURSIVE: [&str; 3] = ["recursive", "multi", "m"];
/// Commands that read options in any position. `test`, `start`, `stop`,
/// `restart`, `dlx` and `create` are absent: they pass options on, as a script
/// name does.
const COMMANDS: &[&str] = &[
    "add",
    "approve-builds",
    "audit",
    "ci",
    "clean",
    "clean-install",
    "dedupe",
    "deploy",
    "fetch",
    "i",
    "ic",
    "import",
    "install",
    "install-clean",
    "install-test",
    "it",
    "la",
    "licenses",
    "link",
    "list",
    "ll",
    "ln",
    "ls",
    "outdated",
    "pack",
    "patch",
    "patch-commit",
    "patch-remove",
    "peers",
    "prune",
    "publish",
    "purge",
    "rb",
    "rebuild",
    "remove",
    "rm",
    "sbom",
    "un",
    "uni",
    "uninstall",
    "unlink",
    "up",
    "update",
    "upgrade",
    "version",
    "why",
];

/// The literal selectors that pnpm itself reads, from the words after `pnpm`.
/// There are none when an option changes the folder the paths start from.
pub(super) fn selectors(words: &[Word]) -> Vec<&str> {
    let mut selectors = Vec::new();
    let mut words = words.iter();
    let mut command = None;
    while let Some(word) = words.next() {
        let text = word.text.as_str();
        if text == "--" {
            break;
        }
        if !text.starts_with('-') {
            match command {
                Some(name) if RUNNERS.contains(&name) => break,
                Some(_) => {}
                None if RECURSIVE.contains(&text) => {}
                None if RUNNERS.contains(&text) || COMMANDS.contains(&text) => {
                    command = Some(text);
                }
                None => break,
            }
            continue;
        }
        let (name, inline) = match text.split_once('=') {
            Some((name, value)) => (name, Some((value, word.dynamic))),
            None => (text, None),
        };
        if FOLDER_OPTIONS.contains(&name) {
            return Vec::new();
        }
        let is_selector = SELECTOR_OPTIONS.contains(&name);
        if !is_selector && !VALUE_OPTIONS.contains(&name) {
            continue;
        }
        let value = inline.or_else(|| words.next().map(|word| (word.text.as_str(), word.dynamic)));
        if let Some((value, false)) = value.filter(|_| is_selector) {
            selectors.push(value);
        }
    }
    selectors
}
