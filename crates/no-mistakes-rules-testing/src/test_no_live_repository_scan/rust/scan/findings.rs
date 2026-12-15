use super::super::{commands::matched_analyzer, matchers::build_finding};
use super::{find_live_arg, CommandTrack, Scanner};
use syn::Expr;

impl Scanner<'_> {
    pub(super) fn is_test_context(&self) -> bool {
        self.path_is_test || self.in_test
    }

    pub(super) fn emit(&mut self, line: usize, target: String, origin: &str, subject: &str) {
        self.findings.push(build_finding(
            self.display_file,
            line,
            target,
            origin,
            subject,
        ));
    }

    pub(super) fn emit_analyzer(&mut self, track: &CommandTrack) {
        if let Some((a, line, origin)) =
            matched_analyzer(track, &self.options.analyzers, self.file_env.fixture_dirs)
        {
            let cmd = &a.command;
            self.emit(
                line,
                format!("analyzer:{cmd}"),
                origin,
                &format!("subprocess analyzer `{cmd}`"),
            );
        }
    }

    pub(super) fn find_live_arg(&self, expr: &Expr) -> Option<(usize, &'static str)> {
        find_live_arg(expr, self.file_env, &self.locals)
    }
}
