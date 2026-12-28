use super::Word;

#[derive(Default)]
pub struct Command {
    // Character offset after the separator (scanner) or at command start (tree).
    pub anchor: usize,
    /// Exclusive end, in character offsets, of the enclosing child shell or function definition.
    pub shell_end: Option<usize>,
    pub dynamic: bool,
    pub pipeline: bool,
    pub pipes_to_next: bool,
    pub redirected_output: bool,
    /// Effect on subsequent commands in this shell, including uncertain calls.
    pub redirects_shell: Redirect,
    pub(super) conditional: bool,
    pub(super) restores_stdout: bool,
    /// The word scanner saw `&&`, `||`, `|` or `|&` after this command.
    pub joins_next: bool,
    /// The word scanner removed a redirection from the command words.
    pub redirected: bool,
    pub words: Vec<Word>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Redirect {
    #[default]
    None,
    Possible,
    Definite,
}

impl Redirect {
    pub(super) fn exec(words: &[Word]) -> Self {
        match words {
            [name] if name.text == "exec" => Self::Definite,
            // An unquoted parameter can disappear entirely, as can quoted "$@".
            [name, args @ ..]
                if name.text == "exec"
                    && args.iter().all(|arg| {
                        matches!(arg.text.as_str(), "$@" | "${@}")
                            || arg.expansion_may_split
                                && arg.parameter_expansions.contains(&(0, arg.text.len()))
                    }) =>
            {
                Self::Possible
            }
            _ => Self::None,
        }
    }

    pub(super) fn conditional(self, conditional: bool) -> Self {
        if conditional {
            self.min(Self::Possible)
        } else {
            self
        }
    }
}

impl Command {
    pub(super) fn inspect_redirect(&mut self, redirected: bool) {
        if redirected {
            self.redirect_output(true);
        }
    }

    pub(super) fn redirect_output(&mut self, direct: bool) {
        self.redirected_output = true;
        self.redirects_shell = if direct {
            Redirect::exec(&self.words)
        } else {
            Redirect::None
        };
        self.restores_stdout = self.redirects_shell == Redirect::None;
    }
}
