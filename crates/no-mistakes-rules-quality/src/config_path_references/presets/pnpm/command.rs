use no_mistakes_actions_engine::shell_words::Word;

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
/// Known flags that take no value.
const BOOLEAN_FLAGS: &[&str] = &[
    "-r",
    "--recursive",
    "-w",
    "--workspace-root",
    "-s",
    "--silent",
    "--if-present",
    "--fail-if-no-match",
    "--no-fail-if-no-match",
    "--report-summary",
    "--parallel",
    "--sequential",
    "--include-workspace-root",
    "--reporter-hide-prefix",
    "--stream",
    "--aggregate-output",
    "--bail",
    "--no-bail",
    "--offline",
    "--prefer-offline",
    "--frozen-lockfile",
    "--no-frozen-lockfile",
    "--ignore-scripts",
    "-P",
    "--prod",
    "-D",
    "--dev",
    "--no-optional",
    "--color",
    "--no-color",
    "--use-stderr",
    "--shell-emulator",
    "--reverse",
    "--sort",
    "--no-sort",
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

/// What pnpm itself reads from the words after `pnpm`.
#[derive(Default)]
pub(super) struct Arguments<'a> {
    pub(super) selectors: Vec<Selector<'a>>,
    /// The folder that `-C` or `--dir` names.
    pub(super) folder: Option<&'a str>,
}

pub(super) struct Selector<'a> {
    pub(super) text: &'a str,
    /// Whether the shell or GitHub puts in a part of the text.
    pub(super) dynamic: bool,
    /// Whether the word contains an unquoted `{` that does not directly follow `$` or `${`.
    pub(super) unquoted_brace: bool,
    /// First dynamic word before this selector while no command was known.
    pub(super) after_dynamic: Option<&'a str>,
}

pub(super) fn arguments(words: &[Word]) -> Arguments<'_> {
    let mut found = Arguments::default();
    let mut words = words.iter();
    let mut command = None;
    let mut after_unknown_option = false;
    let mut after_dynamic = None;
    while let Some(word) = words.next() {
        let text = word.text.as_str();
        if text == "--" {
            break;
        }
        if !text.starts_with('-') {
            let after_option = std::mem::take(&mut after_unknown_option);
            match command {
                Some(name) if RUNNERS.contains(&name) => {
                    if !after_option {
                        break;
                    }
                }
                Some(_) => {}
                None if RECURSIVE.contains(&text) => {}
                None if RUNNERS.contains(&text) || COMMANDS.contains(&text) => {
                    command = Some(text);
                }
                None if after_option => {}
                None if word.dynamic => {
                    after_dynamic.get_or_insert(text);
                }
                None => break,
            }
            continue;
        }
        after_unknown_option = false;
        let (name, inline) = match text.split_once('=') {
            Some((name, value)) => (name, Some((value, word.dynamic, word.unquoted_brace))),
            None => (text, None),
        };
        let is_selector = SELECTOR_OPTIONS.contains(&name);
        let is_folder = FOLDER_OPTIONS.contains(&name);
        if !is_selector && !is_folder && !VALUE_OPTIONS.contains(&name) {
            after_unknown_option = inline.is_none() && !BOOLEAN_FLAGS.contains(&name);
            continue;
        }
        let value = inline.or_else(|| {
            words
                .next()
                .map(|word| (word.text.as_str(), word.dynamic, word.unquoted_brace))
        });
        let Some((text, dynamic, unquoted_brace)) = value else {
            break;
        };
        if is_folder {
            found.folder = Some(text);
        } else if is_selector {
            found.selectors.push(Selector {
                text,
                dynamic,
                unquoted_brace,
                after_dynamic,
            });
        }
    }
    found
}
