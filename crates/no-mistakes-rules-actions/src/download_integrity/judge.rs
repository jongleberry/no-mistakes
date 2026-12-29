use super::env::UrlBindings;
use super::url::{self, dynamic};
use super::words::{self, Dialect};
use super::SkipAnnotationScope;
use serde_yaml::Mapping;

mod command;
mod curl;
mod input_file;
mod level;
mod nested;
mod operands;
mod options;
mod partial;
use partial::Partial;

const MAX_NESTED_DEPTH: usize = 4;

/// Matrix expansion can split one source line inside any substitution.
/// Keep ordinary per-shell skip handling separate from this source map.
pub(super) fn source_skip_lines(script: &str, dialect: Dialect, strict: bool) -> Vec<usize> {
    let root = words::parse_step(script, dialect, strict, true);
    let mut pending = vec![(0, 0, root)];
    let mut lines = Vec::new();
    while let Some((depth, offset, parsed)) = pending.pop() {
        lines.extend(parsed.skip_lines.into_iter().map(|line| offset + line));
        if depth < MAX_NESTED_DEPTH {
            for (line, _, body) in parsed.substitutions {
                let nested = words::parse_step(&body, dialect, strict, true);
                pending.push((depth + 1, offset + line - 1, nested));
            }
        }
    }
    lines
}

pub(super) struct Hit {
    pub(super) url: String,
    pub(super) line: usize,
    pub(super) command: String,
    pub(super) unanalyzable: bool,
    pub(super) uncertain_stdout: bool,
    pub(super) indirect_command: bool,
    /// Commands nested past the depth limit, which were not read.
    pub(super) too_deep: bool,
    /// A check or a line-scoped skip comment covers it.
    dropped: bool,
}

/// What every level of one `run` script shares. Hits keep execution order, so
/// strict sequencing sees a nested download before the command around it.
struct Walk<'a> {
    /// How the step's shell reads its script.
    dialect: Dialect,
    helpers: &'a [String],
    low: bool,
    strict: bool,
    skip_scope: Option<SkipAnnotationScope>,
    hits: Vec<Hit>,
    /// Where the hits a verification would clear start, in strict mode.
    pending_start: usize,
    /// A nested command verifies the script it is in and everything around it.
    /// One in `<(...)` or `>(...)` clears only that body's downloads.
    exempt: bool,
    /// A nested comment skips the whole step.
    step_skipped: bool,
}

/// Where one script sits: the step's own, or one nested inside it.
#[derive(Clone, Copy)]
struct Scope<'s, 'a> {
    /// Lines of the step script above this one.
    line_offset: usize,
    depth: usize,
    /// Partly literal bindings of the enclosing shells, innermost first.
    partial: Option<&'s Partial<'s>>,
    env: StepEnv<'s, 'a>,
}

#[derive(Clone, Copy)]
enum StepEnv<'s, 'a> {
    /// The step's `env` map, not yet read against a script.
    Step(Option<&'a Mapping>),
    /// What the enclosing script left of it.
    Nested(Option<&'s UrlBindings<'a>>),
}

pub(super) fn scan_script(
    script: &str,
    dialect: Dialect,
    helpers: &[String],
    low: bool,
    strict: bool,
    env: Option<&Mapping>,
    skip_scope: Option<SkipAnnotationScope>,
) -> Vec<Hit> {
    if skip_scope == Some(SkipAnnotationScope::Step) && url::has_skip(script) {
        return Vec::new();
    }
    let mut walk = Walk {
        dialect,
        helpers,
        low,
        strict,
        skip_scope,
        hits: Vec::new(),
        pending_start: 0,
        exempt: false,
        step_skipped: false,
    };
    walk.script(
        script,
        Scope {
            line_offset: 0,
            depth: 0,
            partial: None,
            env: StepEnv::Step(env),
        },
    );
    if walk.exempt || walk.step_skipped {
        return Vec::new();
    }
    walk.hits.retain(|hit| !hit.dropped);
    walk.hits
}

pub(super) use operands::filter_trusted;
