use super::super::config::Options;
use super::super::RULE_ID;
use super::commands::{
    extract_chain, extract_chain_method, matched_analyzer, record_chain_on_bound, CommandTrack,
};
use super::eval::apply_join;
use super::functions::collect_fn_returns;
use super::matchers::{
    find_live_arg, has_cfg_test, has_test_attr, match_call_target, path_looks_like_test,
};
use super::provenance::{bind_pat, eval_expr, root_ident, FileEnv, PathKind};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::HashMap;
use std::path::Path;
use syn::visit::{self, Visit};
use syn::{Expr, ExprCall, ExprMethodCall, Item, Stmt};

pub(super) fn scan_file(
    display_file: &str,
    path: &Path,
    parsed: &syn::File,
    options: &Options,
) -> Vec<RuleFinding> {
    let fixture_dirs = options.fixture_dirs();
    let file_env = FileEnv {
        fixture_dirs: &fixture_dirs,
        fn_returns: collect_fn_returns(parsed, &fixture_dirs),
    };
    let mut visitor = Scanner {
        display_file,
        path_is_test: path_looks_like_test(path),
        in_test: false,
        options,
        file_env: &file_env,
        locals: HashMap::new(),
        commands: HashMap::new(),
        findings: Vec::new(),
    };
    visitor.visit_file(parsed);
    visitor.findings
}

struct Scanner<'a> {
    display_file: &'a str,
    path_is_test: bool,
    in_test: bool,
    options: &'a Options,
    file_env: &'a FileEnv<'a>,
    locals: HashMap<String, PathKind>,
    commands: HashMap<String, CommandTrack>,
    findings: Vec<RuleFinding>,
}

impl Scanner<'_> {
    fn is_test_context(&self) -> bool {
        self.path_is_test || self.in_test
    }

    fn emit(&mut self, line: usize, target: String, origin: &str, subject: &str) {
        self.findings.push(RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.to_string(),
            file: self.display_file.to_string(),
            line: line.max(1),
            message: format!(
                "test passes live repository path ({origin}) to {subject} — pass a saved fixture directory under configured `fixtureDirs` or a temporary workspace instead"
            ),
            import: None,
            target: Some(target),
        });
    }

    fn find_live_arg(&self, expr: &Expr) -> Option<(usize, &'static str)> {
        find_live_arg(expr, self.file_env, &self.locals)
    }
}

impl<'ast> Visit<'ast> for Scanner<'_> {
    fn visit_item(&mut self, item: &'ast Item) {
        let prev_test = self.in_test;
        if match item {
            Item::Mod(m) => has_cfg_test(&m.attrs),
            Item::Fn(f) => has_test_attr(&f.attrs) || has_cfg_test(&f.attrs),
            _ => false,
        } {
            self.in_test = true;
        }
        if let Item::Fn(_) = item {
            let prev_locals = std::mem::take(&mut self.locals);
            let prev_cmds = std::mem::take(&mut self.commands);
            visit::visit_item(self, item);
            for track in std::mem::take(&mut self.commands).into_values() {
                if let Some((a, line, origin)) = matched_analyzer(&track, &self.options.analyzers) {
                    self.emit(line, format!("analyzer:{}", a.command), origin, &format!("subprocess analyzer `{}`", a.command));
                }
            }
            self.locals = prev_locals;
            self.commands = prev_cmds;
        } else {
            visit::visit_item(self, item);
        }
        self.in_test = prev_test;
    }

    fn visit_block(&mut self, block: &'ast syn::Block) {
        let saved = self.locals.clone();
        for stmt in &block.stmts {
            self.visit_stmt(stmt);
        }
        self.locals = saved;
    }

    fn visit_stmt(&mut self, stmt: &'ast Stmt) {
        match stmt {
            Stmt::Local(local) => {
                if let Some(init) = &local.init {
                    let is_tracked_cmd = self.is_test_context()
                        && matches!(&local.pat, syn::Pat::Ident(_))
                        && extract_chain(&init.expr, &|e| self.find_live_arg(e)).is_some();
                    if is_tracked_cmd {
                        let env = self.file_env;
                        let locals = &self.locals;
                        if let (syn::Pat::Ident(pat), Some(track)) = (
                            &local.pat,
                            extract_chain(&init.expr, &|e| find_live_arg(e, env, locals)),
                        ) {
                            self.commands.insert(pat.ident.to_string(), track);
                        }
                    } else {
                        self.visit_expr(&init.expr);
                    }
                    let kind = eval_expr(&init.expr, self.file_env, &self.locals);
                    bind_pat(&local.pat, kind, &mut self.locals);
                }
            }
            Stmt::Expr(expr, _) => {
                self.visit_expr(expr);
                if let Expr::Assign(assign) = expr {
                    let kind = eval_expr(&assign.right, self.file_env, &self.locals);
                    if let Some(ident) = root_ident(&assign.left) {
                        self.locals.insert(ident, kind);
                    }
                }
            }
            _ => visit::visit_stmt(self, stmt),
        }
    }

    fn visit_expr_call(&mut self, call: &'ast ExprCall) {
        if self.is_test_context() {
            if let Some(target) = match_call_target(&call.func, self.options) {
                if let Some((line, origin)) = call.args.iter().find_map(|a| self.find_live_arg(a))
                {
                    let (t, subj) = target.split_once('|').unwrap_or((&target, &target));
                    self.emit(line, t.to_string(), origin, subj);
                }
            }
        }
        visit::visit_expr_call(self, call);
    }

    fn visit_expr_method_call(&mut self, call: &'ast ExprMethodCall) {
        if self.is_test_context() {
            if let Some(track) = extract_chain_method(call, &|e| self.find_live_arg(e)) {
                if let Some((a, line, origin)) = matched_analyzer(&track, &self.options.analyzers) {
                    self.emit(line, format!("analyzer:{}", a.command), origin, &format!("subprocess analyzer `{}`", a.command));
                }
                for arg in &call.args {
                    self.visit_expr(arg);
                }
                return;
            }
            if record_chain_on_bound(call, &mut self.commands, &|e| {
                find_live_arg(e, self.file_env, &self.locals)
            }) {
                for arg in &call.args {
                    self.visit_expr(arg);
                }
                return;
            }
            let method = call.method.to_string();
            if self.options.entrypoints.iter().any(|entry| entry == &method) {
                if let Some((line, origin)) = call.args.iter().find_map(|a| self.find_live_arg(a))
                {
                    self.emit(line, format!("entrypoint:{method}"), origin, &format!("analysis entrypoint `{method}`"));
                }
            }
        }
        if call.method == "push" && call.args.len() == 1 {
            if let Some(ident) = root_ident(&call.receiver) {
                let current = self.locals.get(&ident).copied().unwrap_or(PathKind::Other);
                let arg = eval_expr(&call.args[0], self.file_env, &self.locals);
                self.locals.insert(ident, apply_join(current, &call.args[0], arg, self.file_env.fixture_dirs));
            }
        }
        visit::visit_expr_method_call(self, call);
    }
}
