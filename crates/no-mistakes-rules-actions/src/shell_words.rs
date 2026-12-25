pub mod bash_bounds;
mod case_pattern;
mod heredoc;
pub(crate) mod redirect;
mod scan_redirect;
#[cfg(test)]
mod tests;

use redirect::RedirectReader;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    pub text: String,
    pub line: usize,
    pub dynamic: bool,
    pub unquoted_brace: bool,
}

struct Scan {
    out: Vec<Vec<Word>>,
    command: Vec<Word>,
    word: String,
    word_line: usize,
    word_dynamic: bool,
    word_unquoted_brace: bool,
    word_quoted: bool,
    in_word: bool,
    line: usize,
    single: bool,
    double: bool,
    redirects: redirect::Redirects,
}

pub struct ScriptCommands {
    pub commands: Vec<Vec<Word>>,
    pub unterminated_heredoc: bool,
}

pub fn commands(script: &str) -> ScriptCommands {
    let (text, unterminated_heredoc) = heredoc::mask(script);
    let script = case_pattern::mask(script, text);
    let mut scan = Scan {
        out: Vec::new(),
        command: Vec::new(),
        word: String::new(),
        word_line: 1,
        word_dynamic: false,
        word_unquoted_brace: false,
        word_quoted: false,
        in_word: false,
        line: 1,
        single: false,
        double: false,
        redirects: redirect::Redirects::default(),
    };
    let mut chars = script.chars().peekable();
    while let Some(ch) = chars.next() {
        if scan.quoted_escape(ch, &mut chars)
            || scan.quoted(ch)
            || scan.comment(ch, &mut chars)
            || scan.redirect(ch, &mut chars)
        {
            continue;
        }
        if ch == '\n' || ch == ';' || ch == '|' || ch == '&' {
            if ch == '\n' {
                scan.line += 1;
            }
            if (ch == '|' || ch == '&') && chars.peek() == Some(&ch) {
                chars.next();
            }
            scan.finish_word();
            scan.finish_command();
            continue;
        }
        if ch.is_whitespace() {
            scan.finish_word();
            continue;
        }
        scan.push(ch);
    }
    scan.finish_word();
    scan.finish_command();
    ScriptCommands {
        commands: scan.out,
        unterminated_heredoc,
    }
}

impl Scan {
    fn quoted_escape(
        &mut self,
        ch: char,
        chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    ) -> bool {
        if self.single || ch != '\\' {
            return false;
        }
        let Some(next) = chars.next() else {
            return true;
        };
        if next == '\n' {
            self.line += 1;
            return true;
        }
        self.push_literal(next);
        self.word_quoted = true;
        true
    }

    fn quoted(&mut self, ch: char) -> bool {
        if self.single {
            if ch == '\'' {
                self.single = false;
            } else {
                self.line += usize::from(ch == '\n');
                self.word.push(ch);
            }
            return true;
        }
        if self.double && ch != '\\' {
            if ch == '"' {
                self.double = false;
            } else {
                self.line += usize::from(ch == '\n');
                self.word_dynamic |= ch == '$' || ch == '`';
                self.word.push(ch);
            }
            return true;
        }
        if ch == '\'' || ch == '"' {
            self.start();
            self.word_quoted = true;
            self.single = ch == '\'';
            self.double = ch == '"';
            return true;
        }
        false
    }

    fn comment(&mut self, ch: char, chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> bool {
        if ch != '#' || self.in_word {
            return false;
        }
        while chars.peek().is_some_and(|next| *next != '\n') {
            chars.next();
        }
        true
    }

    fn push(&mut self, ch: char) {
        if ch == '{' && !self.word.ends_with('$') && !self.word.ends_with("${") {
            self.word_unquoted_brace = true;
        }
        self.push_literal(ch);
        if ch == '$' || ch == '`' {
            self.word_dynamic = true;
        }
    }

    fn push_literal(&mut self, ch: char) {
        self.start();
        self.word.push(ch);
    }

    fn start(&mut self) {
        if !self.in_word {
            self.word_line = self.line;
            self.in_word = true;
        }
    }

    fn finish_word(&mut self) {
        if self.in_word && !self.is_redirect_operand() && !self.word.is_empty() {
            let dynamic = self.word_dynamic || self.word.contains(['$', '`']);
            self.command.push(Word {
                text: std::mem::take(&mut self.word),
                line: self.word_line,
                dynamic,
                unquoted_brace: self.word_unquoted_brace,
            });
        }
        self.clear_word();
    }

    fn clear_word(&mut self) {
        self.word.clear();
        self.in_word = false;
        self.word_dynamic = false;
        self.word_unquoted_brace = false;
        self.word_quoted = false;
    }

    fn finish_command(&mut self) {
        self.end_redirect();
        if !self.command.is_empty() {
            self.out.push(std::mem::take(&mut self.command));
        }
    }
}
