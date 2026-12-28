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
    /// A conditional redirect is certain within its own branch.
    pub definite_until: usize,
    pub(super) conditional_end: Option<usize>,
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
            [name, args @ ..] if name.text == "exec" && args.iter().all(may_disappear) => {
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

// Literal bytes or a quoted scalar keep at least one argument, even if
// every unquoted substitution and parameter expands to nothing.
fn may_disappear(word: &Word) -> bool {
    if word.quotes.empty_fragment {
        return false;
    }
    word.quoted_expansion.is_some() && matches!(word.text.as_str(), "$@" | "${@}")
        || word.expansion_may_split
            && word.quoted_expansion.is_none()
            && word
                .parameter_expansions
                .iter()
                .map(|(_, len)| len)
                .sum::<usize>()
                + word.quotes.substitution_bytes
                == word.text.len()
}
