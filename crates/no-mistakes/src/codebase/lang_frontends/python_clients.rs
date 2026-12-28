// cspell:ignore starlette testclient
// Reuse the file-read visitor's scoped import bindings, including aliases,
// shadowing and deferred function bodies.
use super::Reads;
use ruff_python_ast::visitor::{walk_stmt, Visitor};
use ruff_python_ast::Stmt;
#[path = "python_client_urls.rs"]
mod urls;
use ruff_python_ast::{Expr, ExprCall};
use ruff_text_size::Ranged;
use urls::{local_path, template};

const FLASK: &str = "<flask app>";
const CLIENT: &str = "<http client>";
pub(super) const POSSIBLE_CLIENT: &str = "<possible http client>";

pub(super) fn may_be_client(binding: &str) -> bool {
    binding.starts_with(CLIENT) || matches!(binding, POSSIBLE_CLIENT | "requests" | "httpx")
}

#[derive(Default)]
pub(in super::super) struct Clients {
    pub paths: Vec<String>,
    gaps: Vec<usize>,
    django: std::collections::BTreeSet<usize>,
}

impl Clients {
    pub(in super::super) fn gap_lines<'a>(
        &'a self,
        source: &'a str,
    ) -> impl Iterator<Item = usize> + 'a {
        self.gaps
            .iter()
            .map(|&offset| memchr::memchr_iter(b'\n', &source.as_bytes()[..offset]).count() + 1)
    }
}

impl Reads<'_, '_> {
    pub(super) fn django_methods(&mut self, class: &ruff_python_ast::StmtClassDef) {
        if class.bases().iter().any(|base| {
            self.named(base, "django.test.TestCase")
                || self.named(base, "django.test.SimpleTestCase")
                || self.named(base, "django.test.TransactionTestCase")
                || self.named(base, "django.test.LiveServerTestCase")
        }) {
            for stmt in &class.body {
                if let ruff_python_ast::Stmt::FunctionDef(method) = stmt {
                    self.clients.django.insert(method.start().to_usize());
                }
            }
        }
    }

    pub(super) fn bind_django_client(&mut self, func: &ruff_python_ast::StmtFunctionDef) {
        if self.clients.django.contains(&func.start().to_usize()) {
            if let Some(first) = func.parameters.iter().next() {
                self.imports
                    .insert(first.name().to_string(), "<django test>".into());
            }
        }
    }

    pub(super) fn factory(&self, value: &Expr) -> Option<String> {
        let Expr::Call(call) = value else { return None };
        let func = &call.func;
        if self.named(func, "flask.Flask") {
            return Some(FLASK.into());
        }
        if let Expr::Attribute(a) = func.as_ref() {
            if a.attr.as_str() == "test_client"
                && (self.named(&a.value, FLASK) || self.factory(&a.value).as_deref() == Some(FLASK))
            {
                return Some(CLIENT.into());
            }
        }
        if self.named(func, "httpx.Client") || self.named(func, "httpx.AsyncClient") {
            let base = match call.arguments.find_keyword("base_url").map(|k| &k.value) {
                Some(Expr::StringLiteral(s)) => s.value.to_str().to_owned(),
                Some(Expr::FString(f)) => template(&f.value),
                Some(_) => String::from('\0'),
                None if call.arguments.keywords.iter().any(|k| k.arg.is_none()) => {
                    String::from('\0')
                }
                None => String::new(),
            };
            return Some(format!("{CLIENT}{base}"));
        }
        [
            "requests.Session",
            "requests.session",
            "requests.sessions.Session",
            "django.test.Client",
            "django.test.AsyncClient",
            "django.test.client.Client",
            "fastapi.testclient.TestClient",
            "starlette.testclient.TestClient",
        ]
        .iter()
        .any(|name| self.named(func, name))
        .then(|| CLIENT.into())
    }

    pub(super) fn client_call(&mut self, call: &ExprCall) {
        let Expr::Attribute(a) = call.func.as_ref() else {
            return;
        };
        if !matches!(
            a.attr.as_str(),
            "get" | "post" | "put" | "delete" | "patch" | "head" | "options"
        ) {
            return;
        }
        let receiver = &a.value;
        let module = self.named(receiver, "requests") || self.named(receiver, "httpx");
        let key = binding(receiver);
        let bound = key.as_ref().and_then(|k| self.imports.get(k));
        let factory = self.factory(receiver);
        let base = if module || (bound.is_none() && self.named(receiver, "<django test>.client")) {
            Some("")
        } else {
            factory
                .as_ref()
                .or(bound)
                .and_then(|s| s.strip_prefix(CLIENT))
        };
        let args = &call.arguments;
        let url = args
            .find_argument_value("url", 0)
            .or_else(|| args.find_keyword("path").map(|k| &k.value));
        let raw = match url {
            // Direct module literals already have ordinary (non-supplemental) edges.
            Some(Expr::StringLiteral(s)) if !module && base.is_some() => {
                s.value.to_str().to_owned()
            }
            Some(Expr::FString(f)) => template(&f.value),
            _ => return,
        };
        if base.is_none() {
            // Avoid treating arbitrary mapping lookups as HTTP requests.
            if bound.is_none() && matches!(receiver.as_ref(), Expr::Name(_)) {
                return;
            }
            if !urls::looks_like_url(&raw) {
                return;
            }
        }
        match local_path(&raw, base) {
            Ok(Some(path)) => self.clients.paths.push(path),
            Ok(None) => {}
            Err(()) => self.clients.gaps.push(call.start().to_usize()),
        }
    }
}

include!("python_client_bindings.rs");
