//! Executable plus leading arguments, after package-manager wrappers.
use super::super::config::AnalyzerCommand;
use no_mistakes_ts_facts::module_facts::arguments::ArgumentValue;
use serde_json::Value;

#[path = "shell_split.rs"]
mod shell;
#[path = "wrappers.rs"]
mod wrappers;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Token {
    Known(String),
    Unknown,
}

#[derive(Clone, Copy)]
pub enum OptionsSlot {
    Absent,
    Unknown,
    Object(usize),
}

pub struct Invocation {
    pub executable: Token,
    pub argv: Vec<Token>,
    pub options: OptionsSlot,
    /// Directory alternatives for a shell command. An unchanged directory uses `cwd`.
    pub shell_dirs: Option<Vec<Option<String>>>,
}

/// `exec` and `execSync` always take a shell string. `spawn` and `spawnSync` do
/// only when `shell` is boolean `true` and the command is not an argument array.
pub fn uses_shell(name: &str, values: &[ArgumentValue]) -> bool {
    if matches!(values.get(1), Some(ArgumentValue::Array(_))) {
        return false;
    }
    matches!(name, "exec" | "execSync")
        || (matches!(name, "spawn" | "spawnSync") && shell::flag_true(values))
}

pub fn launches(values: &[ArgumentValue], shell: bool) -> Vec<Invocation> {
    if shell {
        return shell::splits(values);
    }
    let Some(first) = values.first() else {
        return Vec::new();
    };
    let (argv, options) = match values.get(1) {
        None => (Vec::new(), OptionsSlot::Absent),
        Some(ArgumentValue::Array(items)) => {
            (items.iter().map(token).collect(), options_at(values, 2))
        }
        Some(ArgumentValue::Object(_)) => (Vec::new(), OptionsSlot::Object(1)),
        Some(_) => (vec![Token::Unknown], OptionsSlot::Unknown),
    };
    vec![Invocation {
        executable: token(first),
        argv,
        options,
        shell_dirs: None,
    }]
}

pub fn bun_spawn_launches(values: &[ArgumentValue]) -> Vec<Invocation> {
    match values.first() {
        Some(ArgumentValue::Array(items)) => {
            vec![bun_argv_invocation(items, options_at(values, 1))]
        }
        Some(ArgumentValue::Object(fields)) => match fields.get("cmd") {
            Some(ArgumentValue::Array(items)) => {
                vec![bun_argv_invocation(items, OptionsSlot::Object(0))]
            }
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

fn bun_argv_invocation(items: &[ArgumentValue], options: OptionsSlot) -> Invocation {
    let mut tokens = items.iter().map(token);
    Invocation {
        executable: tokens.next().unwrap_or(Token::Unknown),
        argv: tokens.collect(),
        options,
        shell_dirs: None,
    }
}

fn options_at(values: &[ArgumentValue], index: usize) -> OptionsSlot {
    match values.get(index) {
        None => OptionsSlot::Absent,
        Some(ArgumentValue::Object(_)) => OptionsSlot::Object(index),
        Some(_) => OptionsSlot::Unknown,
    }
}

fn token(value: &ArgumentValue) -> Token {
    match value {
        ArgumentValue::Scalar(Value::String(text)) => Token::Known(text.clone()),
        _ => Token::Unknown,
    }
}

/// The configured command this launch runs, when the executable and leading arguments match.
pub fn matched(invocation: &Invocation, analyzers: &[AnalyzerCommand]) -> Option<String> {
    let lines = command_lines(invocation);
    analyzers.iter().find_map(|analyzer| {
        lines
            .iter()
            .any(|line| prefix(line, &analyzer.command, &analyzer.args))
            .then(|| display(analyzer))
    })
}

pub fn wrapper_dir(invocation: &Invocation) -> Option<String> {
    wrappers::scan_dir(&invocation.executable, &invocation.argv)
}

pub fn unresolved(invocation: &Invocation) -> bool {
    matches!(invocation.executable, Token::Unknown)
        || (invocation.argv.contains(&Token::Unknown)
            && command_lines(invocation)
                .iter()
                .any(|line| matches!(line.first(), Some(Token::Unknown))))
}

fn command_lines(invocation: &Invocation) -> Vec<Vec<Token>> {
    let mut line = vec![invocation.executable.clone()];
    line.extend(invocation.argv.iter().cloned());
    let mut lines = vec![line];
    for _ in 0..4 {
        let current = lines.last().expect("wrapper walk keeps a command line");
        let Some(Token::Known(program)) = current.first() else {
            break;
        };
        let Some((inner, _)) = wrappers::unwrap_line(program, &current[1..]) else {
            break;
        };
        if inner.is_empty() || lines.iter().any(|line| line == &inner) {
            break;
        }
        lines.push(inner);
    }
    lines
}

fn display(analyzer: &AnalyzerCommand) -> String {
    let mut text = analyzer.command.clone();
    for arg in &analyzer.args {
        text.push(' ');
        text.push_str(arg);
    }
    text
}

fn prefix(line: &[Token], command: &str, args: &[String]) -> bool {
    let mut tokens = line.iter();
    let Some(Token::Known(executable)) = tokens.next() else {
        return false;
    };
    if !same_program(executable, command) {
        return false;
    }
    args.iter()
        .all(|expected| matches!(tokens.next(), Some(Token::Known(token)) if token == expected))
}

fn same_program(token: &str, command: &str) -> bool {
    let base = wrappers::basename(token);
    base == command || wrappers::strip_suffix(base) == command
}

#[cfg(test)]
#[path = "command_tests.rs"]
mod command_tests;

#[cfg(test)]
#[path = "tests/command_shell_tests.rs"]
mod shell_tests;

#[cfg(test)]
#[path = "command_wrapper_tests.rs"]
mod wrapper_tests;

#[cfg(test)]
#[path = "command_reporter_tests.rs"]
mod reporter_tests;

#[cfg(test)]
#[path = "command_script_tests.rs"]
mod script_tests;

#[cfg(test)]
mod tests;
